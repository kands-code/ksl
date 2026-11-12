//! 任务句柄与终止原因.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use arcstr::ArcStr;
use ksl_base::name::keywords;
use parking_lot::Mutex;

use super::Value;
use super::data::{data_value, data_value0, result_err, result_ok};

/// 任务终止原因.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitReason {
    Cancelled,
    Failed { message: String },
}

/// 任务的最终结局.
pub type TaskResult = Result<Value, ExitReason>;

/// 任务状态; 终止后保留结局供 Join 读取.
#[derive(Debug, Clone)]
enum TaskStatus {
    Running,
    Finished(TaskResult),
}

/// 任务句柄: 状态与父子关系.
#[derive(Debug)]
pub struct TaskHandle {
    pub id: u64,
    /// 父任务句柄; 已脱离父任务时仍保留, 由 `parent_handle` 过滤.
    pub parent: Option<Arc<TaskHandle>>,
    status: Mutex<TaskStatus>,
    /// 仍存活或尚未启动的子任务; 按编号排序, 使终止时的清理顺序可复现.
    children: Mutex<BTreeSet<u64>>,
    /// 是否已请求取消.
    cancel: AtomicBool,
    /// 是否已通过 `@Detach` 脱离父任务.
    detached: AtomicBool,
    /// 创建时的执行上下文; 任务内 `@Detach` 与 `@Exit` 继承该值.
    execution: bool,
    /// 创建时所属的执行作用域; 失败时按此清理任务.
    scope: u64,
    /// 是否已通过 `@Join` 观察; 已观察的失败不再重复诊断.
    ///
    /// 用 `Arc` 共享给错误记录, 句柄释放后仍能判断该失败是否已被观察.
    observed: Arc<AtomicBool>,
}

impl TaskHandle {
    /// 建立运行中的任务句柄.
    #[must_use]
    pub fn new(id: u64, parent: Option<Arc<TaskHandle>>, execution: bool, scope: u64) -> Self {
        Self {
            id,
            parent,
            status: Mutex::new(TaskStatus::Running),
            children: Mutex::new(BTreeSet::new()),
            cancel: AtomicBool::new(false),
            detached: AtomicBool::new(false),
            execution,
            scope,
            observed: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 创建时所属的执行作用域.
    #[must_use]
    pub fn scope(&self) -> u64 {
        self.scope
    }

    /// 创建时的执行上下文.
    #[must_use]
    pub fn execution(&self) -> bool {
        self.execution
    }

    /// 标记该任务的失败已被 `@Join` 观察.
    pub fn mark_observed(&self) {
        self.observed.store(true, Ordering::Relaxed);
    }

    /// 与错误记录共享的观察标记.
    #[must_use]
    pub fn observation_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.observed)
    }

    /// 标记终止; 已终止时返回 false, 保留最初结局.
    pub fn finish(&self, result: TaskResult) -> bool {
        let mut status = self.status.lock();
        if matches!(*status, TaskStatus::Finished(_)) {
            return false;
        }
        *status = TaskStatus::Finished(result);
        true
    }

    /// 读取终止结局; 未终止时为 None.
    #[must_use]
    pub fn result(&self) -> Option<TaskResult> {
        match &*self.status.lock() {
            TaskStatus::Running => None,
            TaskStatus::Finished(result) => Some(result.clone()),
        }
    }

    /// 只判断状态, 不复制结局.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        matches!(*self.status.lock(), TaskStatus::Finished(_))
    }

    /// 请求取消; 调度器在下一个让出点处理.
    pub fn request_cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// 是否已请求取消.
    #[must_use]
    pub fn cancel_requested(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// 父句柄; 已脱离父任务时为 None.
    #[must_use]
    pub fn parent_handle(&self) -> Option<&Arc<TaskHandle>> {
        if self.detached.load(Ordering::Relaxed) {
            None
        } else {
            self.parent.as_ref()
        }
    }

    /// 是否已脱离父任务.
    #[must_use]
    pub fn is_detached(&self) -> bool {
        self.detached.load(Ordering::Relaxed)
    }

    /// 父链是否包含指定任务; 脱离父链时返回 false.
    #[must_use]
    pub fn reaches(&self, id: u64) -> bool {
        let mut current = Some(self);
        while let Some(handle) = current {
            if handle.id == id {
                return true;
            }
            current = handle.parent_handle().map(Arc::as_ref);
        }
        false
    }

    /// 脱离父任务; 只由 `@Detach` 调用.
    pub fn detach(&self) {
        self.detached.store(true, Ordering::Relaxed);
        self.detach_from_parent();
    }

    /// 遍历终止结果中的值; 环回收标记用.
    pub fn for_each_stored(&self, visit: &mut dyn FnMut(&Value)) {
        if let TaskStatus::Finished(Ok(value)) = &*self.status.lock() {
            visit(value);
        }
    }

    /// 丢弃不可达句柄的终止结果; 只能由环回收在安全点调用.
    pub fn clear_for_gc(&self) {
        // 终止结果中的值一并丢弃.
        *self.status.lock() = TaskStatus::Running;
    }

    /// 登记子任务.
    pub fn add_child(&self, id: u64) {
        self.children.lock().insert(id);
    }

    /// 从父句柄的子列表中移除自身; 只由终止路径调用.
    pub fn detach_from_parent(&self) {
        if let Some(parent) = &self.parent {
            parent.children.lock().remove(&self.id);
        }
    }

    /// 取走并清空子任务编号.
    pub fn take_children(&self) -> Vec<u64> {
        std::mem::take(&mut *self.children.lock()).into_iter().collect()
    }

    /// 取走编号不小于 `mark` 的子任务, 保留更早的子任务.
    pub fn take_children_since(&self, mark: u64) -> Vec<u64> {
        self.children.lock().split_off(&mark).into_iter().collect()
    }
}

impl Drop for TaskHandle {
    fn drop(&mut self) {
        // 逐个摘下父链, 按循环析构.
        let mut parent = self.parent.take();
        while let Some(handle) = parent {
            let Ok(mut handle) = Arc::try_unwrap(handle) else {
                break;
            };
            parent = handle.parent.take();
        }
    }
}

/// 把终止原因转为内置 Data 值.
#[must_use]
pub fn exit_reason_value(reason: &ExitReason) -> Value {
    let names = keywords();
    match reason {
        ExitReason::Cancelled => {
            data_value0(names.exit_reason_.clone(), names.cancelled_.clone())
        },
        ExitReason::Failed { message } => data_value(
            names.exit_reason_.clone(),
            names.failed_.clone(),
            [Value::Str(ArcStr::from(message.as_str()))],
        ),
    }
}

/// 把任务结局转为 `Result[R, ExitReason]`.
#[must_use]
pub fn join_result_value(result: &TaskResult) -> Value {
    match result {
        Ok(value) => result_ok(value.clone()),
        Err(reason) => result_err(exit_reason_value(reason)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 父链的释放不依赖调用栈深度.
    #[test]
    fn task_parent_chain_drops_iteratively() {
        let mut parent = None;
        for id in 0..100_000 {
            parent = Some(Arc::new(TaskHandle::new(id, parent.take(), true, 0)));
        }
        drop(parent);
    }
}
