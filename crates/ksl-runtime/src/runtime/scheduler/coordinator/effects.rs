//! 协调器的效果执行.
//!
//! 抽象机把并发原语交回协调器; 每个效果结束当前片段.
//! 协调器执行效果后把结果交回抽象机, 或让当前任务挂起.
//! 任务与定时器效果在本线程内联执行; I/O 任务提交到线程池或网络引擎.

use super::{
    Arc, Coordinator, Effect, EffectResult, PRELUDE_ID, TaskHandle, Value, Wait, option_none,
    option_some,
};

impl Coordinator {
    /// 执行抽象机交回的效果; 只由协调器线程调用.
    pub(super) fn apply_effect(
        &mut self,
        current: Option<&Arc<TaskHandle>>,
        task: crate::runtime::event::TaskId,
        effect: Effect,
    ) -> EffectResult {
        match effect {
            Effect::SpawnTask { .. } | Effect::Cancel { .. } => {
                self.apply_task_effect(current, effect)
            },
            Effect::SetTimer { .. } | Effect::CancelTimer { .. } => {
                self.apply_timer_effect(current, effect)
            },
            Effect::SubmitIo { .. } => self.apply_io_effect(current, task, effect),
        }
    }

    /// 执行任务生命周期与通信效果.
    pub(super) fn apply_task_effect(
        &mut self,
        current: Option<&Arc<TaskHandle>>,
        effect: Effect,
    ) -> EffectResult {
        match effect {
            Effect::SpawnTask { function, args } => {
                EffectResult::Resume(self.spawn_task(current, function, args))
            },
            Effect::Cancel { target } => {
                let alive = !target.is_finished();
                if alive {
                    target.request_cancel();
                    let current_id = current.map(|handle| handle.id);
                    if current_id != Some(target.id) {
                        self.kill_tasks([target.id]);
                    }
                }
                EffectResult::Resume(Value::Bool(alive))
            },
            _ => unreachable!("apply_task_effect 只处理任务效果"),
        }
    }

    /// 执行延迟消息效果.
    pub(super) fn apply_timer_effect(
        &mut self,
        current: Option<&Arc<TaskHandle>>,
        effect: Effect,
    ) -> EffectResult {
        match effect {
            Effect::SetTimer {
                sender,
                message,
                deadline,
            } => {
                let owner = current.map(|handle| handle.id);
                let scope = self.execution_scope();
                let value = self
                    .set_timer(&sender, message, deadline, owner, scope)
                    .map_or_else(option_none, |id| option_some(Value::U64(id)));
                EffectResult::Resume(value)
            },
            Effect::CancelTimer { id } => {
                let owner = current.map(|handle| handle.id);
                EffectResult::Resume(Value::Bool(self.cancel_timer(id, owner)))
            },
            _ => unreachable!("apply_timer_effect 只处理定时器效果"),
        }
    }

    /// 执行 I/O 效果.
    pub(super) fn apply_io_effect(
        &self,
        current: Option<&Arc<TaskHandle>>,
        task_id: crate::runtime::event::TaskId,
        effect: Effect,
    ) -> EffectResult {
        match effect {
            Effect::SubmitIo { mut task } => {
                let owner = current.map(|handle| handle.id);
                let roots = task.take_roots();
                let forbid_stdin =
                    self.repl_mode && current.is_some_and(|handle| !handle.reaches(PRELUDE_ID));
                let op_id =
                    self.handle
                        .submit_io(task, task_id, owner, self.root, forbid_stdin);
                EffectResult::Park(Wait::Io { op_id, roots })
            },
            _ => unreachable!("apply_io_effect 只处理 I/O 效果"),
        }
    }
}
