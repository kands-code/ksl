//! Channel 端点共享的队列状态.
//!
//! 端点值是 `Value::Sender` 与 `Value::Receiver`; 两者共享同一个句柄.
//! 队列, 关闭标志与端点副本数由互斥量保护, 等待者只记录任务编号.
//! 端点值的最后一个副本释放时自动关闭对应一侧.

use std::collections::VecDeque;
use std::ops::Deref;
use std::sync::Arc;

use parking_lot::Mutex;

use super::Value;

/// 端点已关闭.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closed;

/// 关闭一侧后唤醒等待者的回调.
///
/// 运行时用调度器事件队列实现; 没有运行时服务时为空.
pub type ChannelWake = Arc<dyn Fn(&Arc<ChannelHandle>, u64) + Send + Sync>;

/// 一条 Channel 的共享状态.
pub struct ChannelHandle {
    inner: Mutex<ChannelInner>,
    wake: Option<ChannelWake>,
}

struct ChannelInner {
    queue: VecDeque<Value>,
    /// 未释放的发送端副本数.
    senders: usize,
    /// 未释放的接收端副本数.
    receivers: usize,
    sender_closed: bool,
    receiver_closed: bool,
    waiters: VecDeque<u64>,
}

impl ChannelHandle {
    /// 建立空 Channel; `wake` 在关闭一侧时唤醒等待者.
    #[must_use]
    pub fn new(wake: Option<ChannelWake>) -> Self {
        Self {
            inner: Mutex::new(ChannelInner {
                queue: VecDeque::new(),
                senders: 0,
                receivers: 0,
                sender_closed: false,
                receiver_closed: false,
                waiters: VecDeque::new(),
            }),
            wake,
        }
    }

    /// 投递消息; 返回被唤醒的等待者.
    ///
    /// # Errors
    ///
    /// 发送端或接收端已关闭时返回 `Err`.
    pub fn send(&self, value: Value) -> Result<Option<u64>, Closed> {
        let mut inner = self.inner.lock();
        if inner.sender_closed || inner.receiver_closed {
            return Err(Closed);
        }
        inner.queue.push_back(value);
        Ok(inner.waiters.pop_front())
    }

    /// 尝试接收消息; `Ok(None)` 表示暂时为空, `Err` 表示已关闭.
    ///
    /// # Errors
    ///
    /// 任一端已关闭且队列为空.
    pub fn try_recv(&self) -> Result<Option<Value>, Closed> {
        let mut inner = self.inner.lock();
        if let Some(value) = inner.queue.pop_front() {
            return Ok(Some(value));
        }
        if inner.sender_closed || inner.receiver_closed {
            Err(Closed)
        } else {
            Ok(None)
        }
    }

    /// 队列是否有消息; 只检查不取走.
    #[must_use]
    pub fn has_message(&self) -> bool {
        !self.inner.lock().queue.is_empty()
    }

    /// 任一端是否已关闭.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        let inner = self.inner.lock();
        inner.sender_closed || inner.receiver_closed
    }

    /// 登记等待者; 同一任务只登记一次.
    pub fn register_waiter(&self, task: u64) {
        let mut inner = self.inner.lock();
        if !inner.waiters.contains(&task) {
            inner.waiters.push_back(task);
        }
    }

    /// 移除等待者.
    pub fn remove_waiter(&self, task: u64) {
        self.inner.lock().waiters.retain(|waiter| *waiter != task);
    }

    /// 关闭发送端; 所有发送端副本释放时调用, 也用于显式关闭.
    pub fn close_sender(self: &Arc<Self>) {
        let waiters = {
            let mut inner = self.inner.lock();
            if inner.sender_closed {
                return;
            }
            inner.sender_closed = true;
            if inner.queue.is_empty() {
                inner.waiters.drain(..).collect()
            } else {
                Vec::new()
            }
        };
        self.notify(waiters);
    }

    /// 关闭接收端并丢弃队列; 所有接收端副本释放时调用, 也用于显式关闭.
    pub fn close_receiver(self: &Arc<Self>) {
        let (waiters, queue) = {
            let mut inner = self.inner.lock();
            if inner.receiver_closed {
                return;
            }
            inner.receiver_closed = true;
            (
                inner.waiters.drain(..).collect(),
                std::mem::take(&mut inner.queue),
            )
        };
        self.notify(waiters);
        // 队列可能包含指向自身的端点; 在锁外析构避免重入.
        drop(queue);
    }

    /// 遍历队列中的值; 环回收标记用.
    pub fn trace(&self, visit: &mut dyn FnMut(&Value)) {
        for value in &self.inner.lock().queue {
            visit(value);
        }
    }

    fn retain_sender(&self) {
        self.inner.lock().senders += 1;
    }

    fn retain_receiver(&self) {
        self.inner.lock().receivers += 1;
    }

    fn release_sender(self: &Arc<Self>) {
        let last = {
            let mut inner = self.inner.lock();
            if inner.senders == 0 {
                return;
            }
            inner.senders -= 1;
            inner.senders == 0
        };
        if last {
            self.close_sender();
        }
    }

    fn release_receiver(self: &Arc<Self>) {
        let last = {
            let mut inner = self.inner.lock();
            if inner.receivers == 0 {
                return;
            }
            inner.receivers -= 1;
            inner.receivers == 0
        };
        if last {
            self.close_receiver();
        }
    }

    fn notify(self: &Arc<Self>, waiters: Vec<u64>) {
        let Some(wake) = &self.wake else {
            return;
        };
        for target in waiters {
            wake(self, target);
        }
    }
}

/// Channel 发送端值.
pub struct Sender(Arc<ChannelHandle>);

impl Sender {
    /// 建立发送端并计入副本数.
    #[must_use]
    pub fn new(channel: Arc<ChannelHandle>) -> Self {
        channel.retain_sender();
        Self(channel)
    }

    /// 共享句柄.
    #[must_use]
    pub fn handle(&self) -> &Arc<ChannelHandle> {
        &self.0
    }

    /// 投递消息.
    ///
    /// # Errors
    ///
    /// 发送端或接收端已关闭.
    pub fn send(&self, value: Value) -> Result<Option<u64>, Closed> {
        self.0.send(value)
    }
}

impl Clone for Sender {
    fn clone(&self) -> Self {
        Self::new(Arc::clone(&self.0))
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        self.0.release_sender();
    }
}

impl Deref for Sender {
    type Target = ChannelHandle;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::fmt::Debug for Sender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<sender>")
    }
}

/// Channel 接收端值.
pub struct Receiver(Arc<ChannelHandle>);

impl Receiver {
    /// 建立接收端并计入副本数.
    #[must_use]
    pub fn new(channel: Arc<ChannelHandle>) -> Self {
        channel.retain_receiver();
        Self(channel)
    }

    /// 共享句柄.
    #[must_use]
    pub fn handle(&self) -> &Arc<ChannelHandle> {
        &self.0
    }

    /// 尝试接收消息.
    ///
    /// # Errors
    ///
    /// 任一端已关闭且队列为空.
    pub fn try_recv(&self) -> Result<Option<Value>, Closed> {
        self.0.try_recv()
    }
}

impl Clone for Receiver {
    fn clone(&self) -> Self {
        Self::new(Arc::clone(&self.0))
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        self.0.release_receiver();
    }
}

impl Deref for Receiver {
    type Target = ChannelHandle;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::fmt::Debug for Receiver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<receiver>")
    }
}
