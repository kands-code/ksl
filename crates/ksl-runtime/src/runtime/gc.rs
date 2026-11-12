//! 环回收.
//!
//! 常规释放由 `Arc` 引用计数完成.
//! 本模块只回收引用计数无法释放的环.
//! 不可变的容器值与标量无法独立成环.
//! 环经过 `Closure` 的捕获向量, `TaskHandle` 的结果或 Channel 队列.
//! 标记从调度器状态, 模块运行缓存导出值与宿主额外根出发.
//! 清扫时清空不可达闭包的捕获与不可达任务句柄的存储;
//! 仅由 Channel 队列中的端点形成的自环不在回收范围内.
//! 环被截断后由引用计数释放.
//!
//! 收集器只能在调度器安全点调用: 除传入的根与调度器内部状态外,
//! Rust 栈上不能还有额外的 `Value`, `Closure` 或 `TaskHandle`.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use ksl_value::root::RootSet;
use ksl_value::value::{Capture, Closure, Env, FixCell, TaskHandle, Value};
use parking_lot::Mutex;

/// 弱引用表达到该长度时清理失效项.
const PRUNE_THRESHOLD: usize = 1024;

/// 参与环回收的对象注册表.
///
/// 注册表只保存弱引用, 不延长对象生命周期; 未注册的对象不会被清扫,
/// 仍会被标记遍历; 注册遗漏只降低回收率, 不误清活对象.
#[derive(Default)]
pub(crate) struct GcRegistry {
    closures: Mutex<Vec<Weak<Closure>>>,
    tasks: Mutex<Vec<Weak<TaskHandle>>>,
    /// 上次收集后新登记的候选对象数, 供自动触发判断.
    allocations: AtomicUsize,
    /// 当前登记在表的候选对象数; 惰性清理造成的偏差在下一次收集时归零.
    live: AtomicUsize,
    /// 已执行的收集次数.
    collections: AtomicUsize,
}

impl GcRegistry {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn register_closure(&self, closure: &Arc<Closure>) {
        self.allocations.fetch_add(1, Ordering::Relaxed);
        self.live.fetch_add(1, Ordering::Relaxed);
        let mut closures = self.closures.lock();
        closures.push(Arc::downgrade(closure));
        if closures.len().is_multiple_of(PRUNE_THRESHOLD) {
            let removed = prune(&mut closures);
            self.live.fetch_sub(removed, Ordering::Relaxed);
        }
    }

    pub(crate) fn register_task(&self, task: &Arc<TaskHandle>) {
        self.allocations.fetch_add(1, Ordering::Relaxed);
        self.live.fetch_add(1, Ordering::Relaxed);
        let mut tasks = self.tasks.lock();
        tasks.push(Arc::downgrade(task));
        if tasks.len().is_multiple_of(PRUNE_THRESHOLD) {
            let removed = prune(&mut tasks);
            self.live.fetch_sub(removed, Ordering::Relaxed);
        }
    }

    /// 断开未标记对象上的强引用; 调用前必须完成标记.
    pub(crate) fn sweep(&self, marker: &Marker) {
        let mut closures = self.closures.lock();
        closures.retain(|weak| {
            let Some(closure) = weak.upgrade() else {
                return false;
            };
            if marker.closure_marked(&closure) {
                true
            } else {
                closure.clear_captures();
                false
            }
        });

        let mut tasks = self.tasks.lock();
        tasks.retain(|weak| {
            let Some(task) = weak.upgrade() else {
                return false;
            };
            if marker.task_marked(&task) {
                true
            } else {
                task.clear_for_gc();
                false
            }
        });

        self.live.store(closures.len() + tasks.len(), Ordering::Relaxed);
        self.allocations.store(0, Ordering::Relaxed);
        self.collections.fetch_add(1, Ordering::Relaxed);
    }

    #[must_use]
    pub(crate) fn allocations_since_collection(&self) -> usize {
        self.allocations.load(Ordering::Relaxed)
    }

    /// 当前登记在表的候选对象总数; 自适应收集阈值按它上调.
    #[must_use]
    pub(crate) fn live_candidates(&self) -> usize {
        self.live.load(Ordering::Relaxed)
    }

    /// 已执行的收集次数; 供测试与诊断确认自动触发.
    #[must_use]
    pub(crate) fn collection_count(&self) -> usize {
        self.collections.load(Ordering::Relaxed)
    }
}

fn prune<T>(items: &mut Vec<Weak<T>>) -> usize {
    let before = items.len();
    items.retain(|item| item.strong_count() > 0);
    before - items.len()
}

/// 标记器: 从根出发记录可达闭包与任务句柄.
pub(crate) struct Marker {
    closures: HashSet<usize>,
    tasks: HashSet<usize>,
    channels: HashSet<usize>,
    /// 已展开过的复合对象.
    objects: HashSet<usize>,
    work: Vec<Work>,
}

enum Work {
    Value(Value),
    Task(Arc<TaskHandle>),
}

impl Marker {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            closures: HashSet::new(),
            tasks: HashSet::new(),
            channels: HashSet::new(),
            objects: HashSet::new(),
            work: Vec::new(),
        }
    }

    pub(crate) fn mark_value(&mut self, value: &Value) {
        self.work.push(Work::Value(value.clone()));
    }

    /// 标记一组根值.
    pub(crate) fn mark_roots(&mut self, roots: &RootSet) {
        for value in roots.iter() {
            self.mark_value(value);
        }
    }

    pub(crate) fn mark_task(&mut self, task: &Arc<TaskHandle>) {
        self.work.push(Work::Task(Arc::clone(task)));
    }

    pub(crate) fn mark_channel(&mut self, channel: &Arc<ksl_value::value::ChannelHandle>) {
        self.visit_channel(channel);
    }

    pub(crate) fn mark_env(&mut self, env: &Env) {
        for value in env.values() {
            self.mark_value(value);
        }
    }

    pub(crate) fn mark_captures(&mut self, captures: &[Capture]) {
        for capture in captures {
            match capture {
                Capture::Value(value) => self.mark_value(value),
                Capture::Fix(cell) => self.mark_fix(cell),
                Capture::Missing(_) => {},
            }
        }
    }

    /// 记录只展开一次的对象; 返回是否首次访问.
    pub(crate) fn mark_object(&mut self, address: usize) -> bool {
        self.objects.insert(address)
    }

    /// 展开工作队列, 直到所有可达对象都已标记.
    pub(crate) fn run(&mut self) {
        while let Some(work) = self.work.pop() {
            match work {
                Work::Value(value) => self.visit_value(value),
                Work::Task(task) => self.visit_task(&task),
            }
        }
    }

    #[must_use]
    pub(crate) fn closure_marked(&self, closure: &Arc<Closure>) -> bool {
        self.closures.contains(&address(closure))
    }

    #[must_use]
    pub(crate) fn task_marked(&self, task: &Arc<TaskHandle>) -> bool {
        self.tasks.contains(&address(task))
    }

    pub(crate) fn mark_fix(&mut self, cell: &FixCell) {
        if !self.mark_object(address(cell)) {
            return;
        }
        if let Some(value) = cell.get() {
            self.mark_value(value);
        }
    }

    fn visit_closure(&mut self, closure: &Arc<Closure>) {
        if !self.closures.insert(address(closure)) {
            return;
        }
        let captures = closure.captures();
        self.mark_captures(&captures);
    }

    fn visit_task(&mut self, task: &Arc<TaskHandle>) {
        if !self.tasks.insert(address(task)) {
            return;
        }
        if let Some(parent) = task.parent_handle() {
            self.mark_task(parent);
        }
        task.for_each_stored(&mut |value| self.mark_value(value));
    }

    fn visit_channel(&mut self, channel: &Arc<ksl_value::value::ChannelHandle>) {
        if !self.channels.insert(address(channel)) {
            return;
        }
        channel.trace(&mut |value| self.mark_value(value));
    }

    fn visit_value(&mut self, value: Value) {
        match value {
            Value::Closure(closure) => self.visit_closure(&closure),
            Value::Task(task) => self.visit_task(&task),
            Value::Sender(sender) => self.visit_channel(sender.handle()),
            Value::Receiver(receiver) => self.visit_channel(receiver.handle()),
            Value::Data(data) => {
                if !self.mark_object(address(&data)) {
                    return;
                }
                for field in &data.fields {
                    self.mark_value(field);
                }
            },
            Value::Pair(pair) => {
                if !self.mark_object(address(&pair)) {
                    return;
                }
                self.mark_value(&pair.0);
                self.mark_value(&pair.1);
            },
            Value::List(list) => {
                if !self.mark_object(address(&list)) {
                    return;
                }
                if let ksl_value::value::List::Values(items) = &*list {
                    for item in items {
                        self.mark_value(item);
                    }
                }
            },
            Value::Dict(dict) => {
                if !self.mark_object(address(&dict)) {
                    return;
                }
                for value in dict.values() {
                    self.mark_value(value);
                }
            },
            Value::I64(_)
            | Value::I32(_)
            | Value::U8(_)
            | Value::U32(_)
            | Value::U64(_)
            | Value::F32(_)
            | Value::F64(_)
            | Value::Char(_)
            | Value::Bool(_)
            | Value::Nil
            | Value::Str(_)
            | Value::Builtin(_)
            | Value::Set(_)
            | Value::NativeOpaque(_) => {},
        }
    }
}

fn address<T>(value: &Arc<T>) -> usize {
    Arc::as_ptr(value) as usize
}

#[cfg(test)]
mod tests;
