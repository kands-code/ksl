//! 逐行, 逐块与逐键输入.
//!
//! 管道模式由预读线程供给, 终端按键要求调用方持有原始模式租约.
//! 读取期间以短轮询检查取消标记与控制请求; 未交付的输入退回缓冲.

use std::collections::VecDeque;
use std::io::IsTerminal as _;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use arcstr::ArcStr;
use crossbeam_channel::Receiver;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::{Value, option_none, option_some, result_err, result_ok};

use super::super::display::TerminalShared;
use super::super::service::OutputService;
use super::super::{key_value, stdio_error_other, stdio_error_value, strip_line_ending};
use super::pipe::{self, PipeError, PipeShared};
use super::{Request, acquire, canceled, cancelled, release};
use crate::terminal::state::{RawModeHolder, TerminalState};
use crate::terminal::{Event, KeyEventKind};

/// 输入线程跨请求保留的未消费输入.
///
/// 请求被取消时, 已读入但尚未交付的行不能丢弃.
/// 管道模式的行退回共享预读缓冲; 标准输入是终端而标准输出不是终端时没有预读线程,
/// 行暂存在 `lines` 中.
#[derive(Default)]
pub(super) struct InputBuffer {
    lines: VecDeque<String>,
}

impl InputBuffer {
    /// 取走已消费但未交付的一行.
    pub(super) fn take_line(&mut self) -> Option<String> {
        self.lines.pop_front()
    }
}

/// 读取期间处理控制请求.
///
/// `drain` 返回真表示当前读取应停止, 下一轮由外层先处理 `controls`.
pub(super) struct ReadContext<'a> {
    requests: &'a Receiver<Request>,
    pending: &'a mut VecDeque<Request>,
    controls: &'a mut VecDeque<Request>,
    terminal: &'a mut TerminalState,
    shared: &'a TerminalShared,
}

impl<'a> ReadContext<'a> {
    pub(super) fn new(
        requests: &'a Receiver<Request>,
        pending: &'a mut VecDeque<Request>,
        controls: &'a mut VecDeque<Request>,
        terminal: &'a mut TerminalState,
        shared: &'a TerminalShared,
    ) -> Self {
        Self {
            requests,
            pending,
            controls,
            terminal,
            shared,
        }
    }

    fn drain(&mut self) -> bool {
        while let Ok(request) = self.requests.try_recv() {
            match request {
                Request::RawMode {
                    enable,
                    holder,
                    cancel,
                    done,
                } => {
                    if canceled(&cancel) {
                        done(Err(cancelled()));
                    } else if enable {
                        done(Ok(acquire(self.terminal, holder, self.shared)));
                    } else if self.terminal.holder() == Some(holder) {
                        self.controls.push_front(Request::RawMode {
                            enable,
                            holder,
                            cancel,
                            done,
                        });
                        return true;
                    } else {
                        done(Ok(release(self.terminal, holder, self.shared)));
                    }
                },
                Request::ReleaseHolder { holder } => {
                    if self.terminal.holder() == Some(holder) {
                        self.controls.push_front(Request::ReleaseHolder { holder });
                        return true;
                    }
                },
                Request::ForceReset { done } => {
                    self.controls.push_front(Request::ForceReset { done });
                    return true;
                },
                request => self.pending.push_back(request),
            }
        }
        false
    }
}

/// 读一行标准输入; 不做行编辑.
pub(super) fn read_line(
    cancel: &AtomicBool,
    buffer: &mut InputBuffer,
    shared: &TerminalShared,
    pipe: &PipeShared,
) -> Result<Value, Error> {
    if canceled(cancel) {
        return Err(cancelled());
    }
    if shared.flags().raw_active() {
        return Ok(result_err(stdio_error_value("RawModeActive")));
    }
    // 标准输入不是终端时由预读线程统一消费, 缓冲可跨请求保留.
    if !std::io::stdin().is_terminal() {
        return match pipe::take_line(Some(cancel), pipe) {
            Ok(Some(line)) => Ok(result_ok(option_some(Value::Str(ArcStr::from(line))))),
            Ok(None) => Ok(result_ok(option_none())),
            Err(PipeError::Cancelled) => Err(cancelled()),
            Err(PipeError::Io(error)) => Ok(result_err(stdio_error_other(&error))),
        };
    }
    if let Some(line) = buffer.lines.pop_front() {
        if canceled(cancel) {
            buffer.lines.push_front(line);
            return Err(cancelled());
        }
        return Ok(result_ok(option_some(Value::Str(ArcStr::from(line)))));
    }
    if canceled(cancel) {
        return Err(cancelled());
    }
    match read_stdin_line(shared) {
        Ok(None) => Ok(result_ok(option_none())),
        Ok(Some(line)) => {
            // 读到行后才发现取消: 行已从标准输入消费, 退回缓冲供下一请求.
            if canceled(cancel) {
                buffer.lines.push_back(line);
                return Err(cancelled());
            }
            Ok(result_ok(option_some(Value::Str(ArcStr::from(line)))))
        },
        Err(error) => Ok(result_err(stdio_error_other(&error.to_string()))),
    }
}

/// 从标准输入读一行并去掉行尾; EOF 返回 None.
fn read_stdin_line(shared: &TerminalShared) -> std::io::Result<Option<String>> {
    let mut raw = String::new();
    match std::io::stdin().read_line(&mut raw) {
        Ok(0) => Ok(None),
        Ok(_) => {
            track_stdin_echo(shared, &raw);
            Ok(Some(strip_line_ending(raw)))
        },
        Err(error) => Err(error),
    }
}

/// 把刚读到的输入回显计入标准输出跟踪.
///
/// 回显由终端行规程写到终端设备, 只有标准输出也是终端时才与程序输出在同一位置.
/// 未以换行结束时, 光标仍停在输入末尾.
fn track_stdin_echo(shared: &TerminalShared, raw: &str) {
    if std::io::stdout().is_terminal() {
        shared.stdio().track_terminal_echo(raw.ends_with('\n'));
    }
}

/// 读键期间要求当前任务持有终端原始模式; 由 `@WithRawMode` 获取租约.
/// 只返回建模过的按键: 松开事件, 修饰键自身与媒体键一类事件被忽略.
pub(super) fn read_key(
    holder: RawModeHolder,
    cancel: &AtomicBool,
    ctx: &mut ReadContext<'_>,
    shared: &TerminalShared,
    output: &OutputService,
) -> Result<Value, Error> {
    // 应答输入请求前先冲刷已有输出.
    output.flush()?;
    if !std::io::stdin().is_terminal() {
        return Ok(result_err(stdio_error_value("NotATerminal")));
    }
    match ctx.terminal.holder() {
        None => return Ok(result_err(stdio_error_value("RawModeRequired"))),
        Some(current) if current != holder => {
            return Ok(result_err(stdio_error_value("RawModeHeld")));
        },
        Some(_) => {},
    }
    let value = loop {
        if ctx.drain() {
            return Ok(result_err(stdio_error_value("Unavailable")));
        }
        if canceled(cancel) {
            return Err(cancelled());
        }
        match shared.terminal().poll(Duration::from_millis(50)) {
            Ok(true) => match shared.terminal().read() {
                Ok(Event::Key(key))
                    if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) =>
                {
                    if let Some(value) = key_value(key) {
                        break value;
                    }
                },
                Ok(_) => {},
                Err(error) => {
                    return Ok(result_err(stdio_error_other(&format!(
                        "读取按键失败: {error}"
                    ))));
                },
            },
            Ok(false) => {},
            Err(error) => {
                return Ok(result_err(stdio_error_other(&format!("轮询按键失败: {error}"))));
            },
        }
    };
    Ok(result_ok(value))
}

/// 读取一块字节; 有数据即返回, 至多 `max` 字节.
///
/// 终端上要求当前任务持有原始模式; 标准输入不是终端时从管道缓冲读取.
pub(super) fn read_chunk(
    max: usize,
    holder: RawModeHolder,
    cancel: &AtomicBool,
    terminal: &TerminalState,
    shared: &TerminalShared,
    pipe: &PipeShared,
) -> Result<Value, Error> {
    if std::io::stdin().is_terminal() {
        match terminal.holder() {
            None => return Ok(result_err(stdio_error_value("RawModeRequired"))),
            Some(current) if current != holder => {
                return Ok(result_err(stdio_error_value("RawModeHeld")));
            },
            Some(_) => {},
        }
        return read_terminal_chunk(max, cancel);
    }
    let _ = shared;
    match pipe::take_chunk(max, Some(cancel), pipe) {
        Ok(Some(bytes)) => Ok(result_ok(option_some(Value::List(std::sync::Arc::new(
            ksl_value::value::List::u8s(bytes),
        ))))),
        Ok(None) => Ok(result_ok(option_none())),
        Err(PipeError::Cancelled) => Err(cancelled()),
        Err(PipeError::Io(error)) => Ok(result_err(stdio_error_other(&error))),
    }
}

/// 从终端读取一块字节; 读完才检查取消, 取消时已读字节丢弃.
fn read_terminal_chunk(max: usize, cancel: &AtomicBool) -> Result<Value, Error> {
    use std::io::Read as _;

    let mut buffer = vec![0u8; max];
    match std::io::stdin().read(&mut buffer) {
        Ok(0) => Ok(result_ok(option_none())),
        Ok(count) => {
            buffer.truncate(count);
            if canceled(cancel) {
                return Err(cancelled());
            }
            Ok(result_ok(option_some(Value::List(std::sync::Arc::new(
                ksl_value::value::List::u8s(buffer),
            )))))
        },
        Err(error) => Ok(result_err(stdio_error_other(&format!(
            "读取标准输入失败: {error}"
        )))),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use ksl_value::value::Value;

    use super::super::pipe;
    use super::{InputBuffer, read_line};
    use crate::io::display::TerminalShared;
    use crate::terminal::session;

    #[test]
    fn read_line_rejects_raw_mode() {
        let _guard = session::TEST_LOCK.lock().expect("终端状态测试锁");
        let shared = TerminalShared::new();
        shared.flags().mark_raw();
        let mut buffer = InputBuffer::default();
        let cancel = AtomicBool::new(false);
        let pipe = pipe::shared();
        let value = read_line(&cancel, &mut buffer, &shared, &pipe).expect("模式错误应可恢复");
        shared.flags().clear_raw();
        let Value::Data(result) = value else {
            panic!("结果应为 Result");
        };
        assert_eq!(result.variant.as_str(), "Err");
        let Value::Data(error) = &result.fields[0] else {
            panic!("错误负载应为 StdioError");
        };
        assert_eq!(error.variant.as_str(), "RawModeActive");
    }
}
