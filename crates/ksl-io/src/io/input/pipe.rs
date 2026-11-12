//! 管道模式的预读缓冲.
//!
//! 标准输入不是终端时由专用线程持续读取, 消费端按行或按块从缓冲取字节.
//! 缓冲达到上限后读取线程暂停, 为下游施加背压.

use std::collections::VecDeque;
use std::io::Read as _;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use parking_lot::{Condvar, Mutex, MutexGuard};

use super::canceled;

/// 预读缓冲上限, 按未消费字节计; 单行自身可以超过上限.
const BUFFER_LIMIT: usize = 4 * 1024;

/// 预读缓冲.
#[derive(Default)]
struct Buffer {
    data: VecDeque<u8>,
    closed: bool,
    error: Option<String>,
    /// 是否有行读取正在等待换行; 为真时预读线程不受缓冲上限限制.
    line_waiting: bool,
}

impl Buffer {
    /// 预读线程是否需要暂停; 行读取等待换行时不暂停.
    fn should_pause(&self) -> bool {
        self.data.len() >= BUFFER_LIMIT && !self.closed && !self.line_waiting
    }
}

/// 共享预读缓冲.
#[derive(Clone)]
pub(super) struct PipeShared(Arc<(Mutex<Buffer>, Condvar)>);

impl PipeShared {
    fn lock(&self) -> MutexGuard<'_, Buffer> {
        self.0.0.lock()
    }

    fn notify_all(&self) {
        self.0.1.notify_all();
    }

    fn wait(&self, buffer: &mut MutexGuard<'_, Buffer>) {
        self.0.1.wait(buffer);
    }

    fn wait_for(&self, buffer: &mut MutexGuard<'_, Buffer>, timeout: Duration) {
        self.0.1.wait_for(buffer, timeout);
    }
}

pub(super) fn shared() -> PipeShared {
    PipeShared(Arc::new((Mutex::new(Buffer::default()), Condvar::new())))
}

/// 预读线程异常退出时的兜底.
///
/// 线程 panic 不会执行循环末尾的收尾; 守卫把缓冲标记为已关闭,
/// 避免消费端在永远不会到来的行上等待.
struct ReaderGuard {
    pipe: PipeShared,
}

impl Drop for ReaderGuard {
    fn drop(&mut self) {
        let mut buffer = self.pipe.lock();
        if !buffer.closed {
            buffer.closed = true;
            buffer.error = Some("管道输入线程异常".to_string());
            self.pipe.notify_all();
        }
    }
}

/// 启动管道预读线程; 只在标准输入不是终端时调用.
pub(super) fn start_reader(pipe: PipeShared) {
    let failure = pipe.clone();
    let started = std::thread::Builder::new()
        .name("ksl-pipe-input".to_owned())
        .spawn(move || {
            let _guard = ReaderGuard { pipe: pipe.clone() };
            let mut chunk = [0u8; 4096];
            loop {
                // 缓冲满时暂停读取; 消费端取走数据后会唤醒.
                // 行读取等待换行时不受上限限制, 否则超长行会与预读线程互相等待.
                {
                    let mut buffer = pipe.lock();
                    while buffer.should_pause() {
                        pipe.wait(&mut buffer);
                    }
                    if buffer.closed {
                        break;
                    }
                }
                match std::io::stdin().read(&mut chunk) {
                    Ok(0) => {
                        let mut buffer = pipe.lock();
                        buffer.closed = true;
                        pipe.notify_all();
                        break;
                    },
                    Ok(count) => {
                        let mut buffer = pipe.lock();
                        buffer.data.extend(chunk[..count].iter().copied());
                        pipe.notify_all();
                    },
                    Err(error) => {
                        let mut buffer = pipe.lock();
                        buffer.error = Some(error.to_string());
                        buffer.closed = true;
                        pipe.notify_all();
                        break;
                    },
                }
            }
        });
    if started.is_err() {
        let mut buffer = failure.lock();
        buffer.error = Some("无法启动管道输入线程".to_string());
        buffer.closed = true;
        failure.notify_all();
    }
}

/// 管道读取的失败类别; 取消与宿主读取错误走不同的语言层映射.
#[derive(Debug)]
pub(super) enum PipeError {
    Cancelled,
    Io(String),
}

/// 从管道缓冲取一行; 缓冲为空时等待预读线程.
pub(super) fn take_line(
    cancel: Option<&AtomicBool>,
    pipe: &PipeShared,
) -> Result<Option<String>, PipeError> {
    loop {
        if cancel.is_some_and(canceled) {
            return Err(PipeError::Cancelled);
        }
        let mut buffer = pipe.lock();
        let ready = buffer
            .data
            .iter()
            .position(|byte| *byte == b'\n')
            .map(|index| index + 1)
            .or_else(|| buffer.closed.then_some(buffer.data.len()));
        if let Some(len) = ready {
            if cancel.is_some_and(canceled) {
                return Err(PipeError::Cancelled);
            }
            let bytes: Vec<u8> = buffer.data.drain(..len).collect();
            pipe.notify_all();
            if len == 0 {
                return closed(&buffer);
            }
            if cancel.is_some_and(canceled) {
                for byte in bytes.into_iter().rev() {
                    buffer.data.push_front(byte);
                }
                pipe.notify_all();
                return Err(PipeError::Cancelled);
            }
            return decode_line(bytes);
        }
        if buffer.closed {
            return closed(&buffer);
        }
        // 通知预读线程继续读取, 直到出现换行或 EOF.
        buffer.line_waiting = true;
        pipe.notify_all();
        pipe.wait_for(&mut buffer, Duration::from_millis(50));
        buffer.line_waiting = false;
    }
}

/// 从管道缓冲取一块字节; 有数据即返回, 至多 `max` 字节.
pub(super) fn take_chunk(
    max: usize,
    cancel: Option<&AtomicBool>,
    pipe: &PipeShared,
) -> Result<Option<Vec<u8>>, PipeError> {
    loop {
        if cancel.is_some_and(canceled) {
            return Err(PipeError::Cancelled);
        }
        let mut buffer = pipe.lock();
        if !buffer.data.is_empty() {
            let len = buffer.data.len().min(max);
            let bytes: Vec<u8> = buffer.data.drain(..len).collect();
            pipe.notify_all();
            return Ok(Some(bytes));
        }
        if buffer.closed {
            return closed(&buffer);
        }
        pipe.wait_for(&mut buffer, Duration::from_millis(50));
    }
}

/// 缓冲已关闭时的结果.
fn closed<T>(buffer: &Buffer) -> Result<Option<T>, PipeError> {
    match &buffer.error {
        Some(error) => Err(PipeError::Io(error.clone())),
        None => Ok(None),
    }
}

/// 去掉行尾并解码一行; 非法 UTF-8 只报告错误.
fn decode_line(mut bytes: Vec<u8>) -> Result<Option<String>, PipeError> {
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| PipeError::Io("标准输入不是有效 UTF-8".to_string()))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{BUFFER_LIMIT, PipeError, ReaderGuard, shared, take_chunk, take_line};

    #[test]
    fn reader_guard_closes_waiting_buffer() {
        let pipe = shared();
        drop(ReaderGuard { pipe: pipe.clone() });
        assert!(matches!(take_line(None, &pipe), Err(PipeError::Io(_))));
        assert!(matches!(take_chunk(8, None, &pipe), Err(PipeError::Io(_))));
    }

    #[test]
    fn line_longer_than_limit_is_delivered() {
        let pipe = shared();
        let feeder = pipe.clone();
        let total = BUFFER_LIMIT * 2;
        let handle = std::thread::spawn(move || {
            let mut sent = 0;
            loop {
                let mut buffer = feeder.lock();
                let start = std::time::Instant::now();
                while buffer.should_pause() {
                    if start.elapsed() >= Duration::from_secs(1) {
                        buffer.closed = true;
                        buffer.error = Some("预读等待超时".to_string());
                        feeder.notify_all();
                        return;
                    }
                    feeder.wait_for(&mut buffer, Duration::from_millis(50));
                }
                if buffer.closed {
                    return;
                }
                if sent == total {
                    buffer.data.push_back(b'\n');
                    buffer.closed = true;
                    feeder.notify_all();
                    return;
                }
                let end = (sent + 1024).min(total);
                buffer.data.extend((sent..end).map(|_| b'a'));
                sent = end;
                feeder.notify_all();
            }
        });
        let line = take_line(None, &pipe)
            .expect("长行应读取成功")
            .expect("长行应存在");
        assert_eq!(line.len(), total);
        handle.join().expect("预读线程不应 panic");
    }
}
