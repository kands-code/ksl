//! 协调器的延迟投递.
//!
//! 定时器按截止时刻排序; 取消或接收端关闭后条目惰性失效.
//! 定时器持有发送端副本, 消息在触发前是环回收根.

use ksl_value::value::{Sender, Value};

use super::{Coordinator, Instant};

/// 一次延迟投递.
pub(crate) struct SendTimer {
    pub(super) sender: Sender,
    owner: Option<u64>,
    pub(super) scope: u64,
    pub(super) message: Value,
}

impl Coordinator {
    pub(super) fn take_due_send_timers(&mut self, now: Instant) -> Vec<SendTimer> {
        self.send_timers
            .take_due(now)
            .into_iter()
            .map(|(_, timer)| timer)
            .collect()
    }

    pub(in crate::runtime::scheduler) fn next_send_deadline(&mut self) -> Option<Instant> {
        self.send_timers.next_deadline()
    }

    /// 登记一次延迟投递; 接收端已关闭时返回 None.
    pub(in crate::runtime::scheduler) fn set_timer(
        &mut self,
        sender: &Sender,
        message: Value,
        deadline: Instant,
        owner: Option<u64>,
        scope: u64,
    ) -> Option<u64> {
        if sender.is_closed() {
            return None;
        }
        let id = self.next_timer;
        self.next_timer += 1;
        self.send_timers.insert(
            deadline,
            id,
            SendTimer {
                sender: sender.clone(),
                owner,
                scope,
                message,
            },
        );
        Some(id)
    }

    /// 取消尚未触发的定时消息; 只有创建者可以取消.
    pub(in crate::runtime::scheduler) fn cancel_timer(
        &mut self,
        id: u64,
        owner: Option<u64>,
    ) -> bool {
        let can_cancel = self
            .send_timers
            .get(&id)
            .is_some_and(|timer| timer.owner == owner);
        if !can_cancel {
            return false;
        }
        self.send_timers.remove(&id).is_some()
    }

    #[must_use]
    pub(in crate::runtime::scheduler) fn has_send_timers(&self) -> bool {
        !self.send_timers.is_empty()
    }

    /// 触发到期的延迟投递.
    pub(in crate::runtime::scheduler) fn fire_send_timers(&mut self) {
        // 没有延迟消息时不取当前时间.
        if self.send_timers.is_empty() {
            return;
        }
        let due = self.take_due_send_timers(Instant::now());
        for timer in due {
            if let Ok(Some(target)) = timer.sender.send(timer.message) {
                self.wake_channel(target, timer.sender.handle());
            }
        }
    }
}
