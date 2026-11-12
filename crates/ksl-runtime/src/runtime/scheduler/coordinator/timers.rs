//! 协调器的任务定时器.
//!
//! 每个任务至多一个活动定时器; 睡眠与带超时的 Channel 等待共用该堆.

use ksl_value::value::result_ok;

use super::{Coordinator, Duration, Error, ErrorKind, Instant, Span, Value, option_none};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum TimerKind {
    Sleep,
    ReceiveChannel,
}

impl Coordinator {
    pub(super) fn add_timer(
        &mut self,
        millis: u64,
        task: u64,
        kind: TimerKind,
        span: Span,
    ) -> Result<(), Error> {
        let duration = Duration::from_millis(millis);
        let Some(deadline) = Instant::now().checked_add(duration) else {
            return Err(Error::runtime(ErrorKind::TimeoutOutOfRange, Some(span)));
        };
        self.timers.insert(deadline, task, kind);
        Ok(())
    }

    pub(in crate::runtime::scheduler) fn fire_timers(&mut self) {
        // 没有活动定时器时不取当前时间.
        if self.timers.is_empty() {
            return;
        }
        for (task, kind) in self.timers.take_due(Instant::now()) {
            let value = match kind {
                TimerKind::Sleep => Value::Nil,
                TimerKind::ReceiveChannel => result_ok(option_none()),
            };
            self.resume_task(task, value);
        }
    }
}
