//! 协作式调度器.
//!
//! 顶层语句与 `@Main` 在 Prelude 中执行, 与任务由协调器按指令预算轮转.
//! 全部片段在调度线程内联执行.
//! 调度器持有就绪队列, 任务表, 定时器与等待表. I/O 完成与并发原语经统一事件队列回到调度器.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use crossbeam_channel::unbounded;
use ksl_diagnostics::error::{ErrorKind, RuntimeError as Error};
use ksl_io::io::{IoConfig, IoRuntime};
use ksl_value::root::RootSet;
use ksl_value::value::{Env, Value};
use parking_lot::Mutex;

use super::gc::{GcRegistry, Marker};

mod coordinator;
mod ingress;

use coordinator::Coordinator;
pub(crate) use ingress::SchedulerHandle;

/// 每个任务一次调度的指令预算.
const BUDGET: usize = 1000;

/// 根作用域登记表; 编号用于乱序释放时定位.
type RootEntries = Vec<(u64, RootSet)>;

/// 默认在新登记候选对象达到该数量后自动收集一次.
const DEFAULT_GC_THRESHOLD: usize = 4096;

/// 协作式调度器.
///
/// 对外是宿主使用的门面; 任务状态由 `Coordinator` 持有.
pub struct Scheduler {
    handle: SchedulerHandle,
    gc: Arc<GcRegistry>,
    coordinator: Coordinator,
    /// 宿主在安全点需要保留的额外根; 根作用域用 RAII 登记.
    extra_roots: Arc<Mutex<RootEntries>>,
    /// 根作用域编号.
    next_root: AtomicU64,
    /// 新候选对象达到该数量时自动收集; 0 表示关闭自动收集.
    gc_threshold: Arc<AtomicUsize>,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl Scheduler {
    /// 新调度器; 使用默认 I/O 配置.
    #[must_use]
    pub fn new() -> Self {
        Self::with_io(Arc::new(IoRuntime::new(IoConfig::default())))
    }

    /// 以给定 I/O 运行时建立调度器; 供宿主注入命令行配置.
    #[must_use]
    pub fn with_io(io: Arc<IoRuntime>) -> Self {
        let gc = Arc::new(GcRegistry::new());
        let slice_budget = Arc::new(AtomicUsize::new(BUDGET));
        let gc_threshold = Arc::new(AtomicUsize::new(DEFAULT_GC_THRESHOLD));
        let (events, inbox) = unbounded();
        let (handle, ingress) = SchedulerHandle::new(Arc::clone(&gc), io, events);
        let coordinator =
            Coordinator::new(handle.clone(), ingress, inbox, Arc::clone(&slice_budget));
        Self {
            handle,
            gc,
            coordinator,
            extra_roots: Arc::new(Mutex::new(Vec::new())),
            next_root: AtomicU64::new(1),
            gc_threshold,
        }
    }

    /// 注入命令行参数, `Args` 内置函数读取.
    ///
    /// 参数在启动后由全部任务共享, 任务内读取结果与 Prelude 一致.
    pub fn set_args(&mut self, args: Vec<String>) {
        let args = Value::list(args.into_iter().map(|arg| Value::string(&arg)).collect());
        self.handle.set_args(args.clone());
        self.coordinator.set_args(args);
    }

    /// 设置图形服务; 宿主按构建特性与运行上下文注入.
    pub fn set_graphics(&mut self, graphics: Option<Arc<ksl_graphics::GraphicsService>>) {
        self.coordinator.set_graphics(graphics);
    }

    /// 设置音频服务; 宿主按构建特性与运行上下文注入.
    pub fn set_audio(&mut self, audio: Option<Arc<ksl_audio::AudioService>>) {
        self.coordinator.set_audio(audio);
    }

    /// 替换 Prelude 环境; 模块加载与 REPL 导出重绑定使用.
    pub fn set_globals(&mut self, env: Env) {
        self.coordinator.set_globals(env);
    }

    /// 当前 Prelude 全局环境.
    #[must_use]
    pub fn globals(&self) -> &Env {
        self.coordinator.globals()
    }

    /// 快照 Prelude 全局环境; 交互模式在输入失败时回滚到快照.
    ///
    /// 快照在回滚前只由返回的检查点持有; 检查点自带根作用域,
    /// 执行中途的环回收不会清空其中闭包的捕获.
    #[must_use]
    pub fn snapshot_globals(&self) -> GlobalsCheckpoint {
        let env = self.coordinator.globals().clone();
        let root = self.root_env_scope(&env);
        GlobalsCheckpoint { env, root }
    }

    /// 恢复 Prelude 全局环境快照.
    pub fn restore_globals(&mut self, checkpoint: GlobalsCheckpoint) {
        let GlobalsCheckpoint { env, root } = checkpoint;
        self.coordinator.set_globals(env);
        drop(root);
    }

    /// 登记一组额外根; 守卫释放时自动注销.
    ///
    /// 执行中途收集时, 调度器状态之外的 `Value` 只能通过根作用域保住:
    /// 模块导出值, 回滚快照与宿主自持值.
    pub fn root_scope(&self, roots: impl Into<RootSet>) -> RootGuard {
        let roots = roots.into();
        if roots.is_empty() {
            return RootGuard {
                roots: Arc::clone(&self.extra_roots),
                id: None,
            };
        }
        let id = self.next_root.fetch_add(1, Ordering::Relaxed);
        self.extra_roots.lock().push((id, roots));
        RootGuard {
            roots: Arc::clone(&self.extra_roots),
            id: Some(id),
        }
    }

    /// 登记环境中已初始化的值.
    pub fn root_env_scope(&self, env: &Env) -> RootGuard {
        self.root_scope(RootSet::from_env(env))
    }

    /// 设置自动收集阈值下限; 实际触发阈值随存活候选规模自适应上调.
    /// 0 表示关闭自动收集.
    pub fn set_gc_threshold(&mut self, threshold: usize) {
        self.gc_threshold.store(threshold, Ordering::Relaxed);
    }

    /// 已执行的收集次数; 供测试与诊断确认自动触发.
    #[must_use]
    pub fn collection_count(&self) -> usize {
        self.gc.collection_count()
    }

    /// 调整单次调度的指令预算; 供测试缩小规模.
    #[cfg(test)]
    pub(crate) fn set_slice_budget(&self, budget: usize) {
        self.coordinator.set_slice_budget(budget);
    }

    fn should_collect(&self) -> bool {
        let threshold = self.gc_threshold.load(Ordering::Relaxed);
        if threshold == 0 {
            return false;
        }
        // 阈值随存活候选规模上调: 标记成本正比于存活对象总数,
        // 按存活数比例触发, 使每个新候选分摊的标记成本保持为常数.
        let adaptive = (self.gc.live_candidates() / 4).max(threshold);
        self.gc.allocations_since_collection() >= adaptive
    }

    /// 新候选对象达到阈值时收集一次; 只在调度器循环的安全点调用.
    fn maybe_collect_cycles(&mut self) {
        if self.should_collect() {
            self.collect_cycles(&[]);
        }
    }

    /// 回收引用计数无法释放的环.
    ///
    /// 只能在安全点调用: 除 `external_roots` 与本调度器内部状态外,
    /// Rust 栈上不能还有额外的 `Value`, `Closure` 或 `TaskHandle`.
    /// 调度循环不在推进片段时, 全部机器都在任务表中; 在途 I/O 任务不携带可成环的值.
    pub fn collect_cycles(&mut self, external_roots: &[Value]) {
        let mut marker = Marker::new();
        self.trace_roots(&mut marker);
        for value in external_roots {
            marker.mark_value(value);
        }
        marker.run();
        self.gc.sweep(&marker);
    }

    fn trace_roots(&self, marker: &mut Marker) {
        self.trace_host_roots(marker);
        self.coordinator.trace(marker);
    }

    /// 宿主额外根的标记; 任务根由协调器遍历.
    fn trace_host_roots(&self, marker: &mut Marker) {
        let roots = self.extra_roots.lock();
        for (_, values) in roots.iter() {
            marker.mark_roots(values);
        }
    }

    /// 以模块初始化上下文运行一个执行视图, 直到当前程序结束.
    ///
    /// 编译由调用方完成; 调度器只负责执行.
    ///
    /// # Errors
    ///
    /// Prelude 的运行时错误或 `@Exit` 在此返回.
    pub fn run_linear(&mut self, program: ksl_plan::Program) -> Result<Value, Error> {
        self.coordinator.start_linear(program, false);
        self.loop_run()
    }

    /// 以执行上下文运行一个执行视图, 直到当前程序结束.
    ///
    /// # Errors
    ///
    /// Prelude 的运行时错误或 `@Exit` 在此返回.
    pub fn run_linear_execution(&mut self, program: ksl_plan::Program) -> Result<Value, Error> {
        self.coordinator.start_linear(program, true);
        self.loop_run()
    }

    /// 设置是否处于交互会话.
    pub fn set_repl_mode(&mut self, repl: bool) {
        self.coordinator.set_repl_mode(repl);
    }

    /// 开始一次执行作用域.
    pub fn begin_execution_scope(&mut self) {
        self.coordinator.begin_execution_scope();
    }

    /// 当前执行作用域编号.
    #[must_use]
    pub fn execution_scope(&self) -> u64 {
        self.coordinator.execution_scope()
    }

    /// 模块初始化标记; 之后启动的直接子任务属于本次模块初始化.
    #[must_use]
    pub fn module_init_mark(&self) -> u64 {
        self.coordinator.module_init_mark()
    }

    /// 结束一次执行作用域.
    ///
    /// 成功时取消顶层启动且未脱离的任务; 失败时取消本次执行启动的全部任务与定时器,
    /// 包括已 `@Detach` 的任务.
    pub fn finish_execution(&mut self, success: bool) {
        if success {
            self.coordinator.kill_prelude_children();
        } else {
            self.coordinator.kill_execution_scope();
        }
    }

    /// 模块初始化结束: 取消本次初始化启动且未脱离的任务.
    pub fn finish_module_init(&mut self, mark: u64) {
        self.coordinator.kill_prelude_children_since(mark);
    }

    /// 终止全部任务与定时器; 程序结束或 REPL 退出时调用.
    pub fn finish_program(&mut self) {
        self.coordinator.kill_all();
    }

    /// 终止全部任务与定时器, 清空运行时状态; 调度器关闭时调用.
    pub fn shutdown(&mut self) {
        self.coordinator.clear_prelude();
        self.coordinator.kill_all();
        self.handle.clear_runtime_state();
    }

    /// 取走未观察的任务运行时错误; 宿主负责渲染.
    ///
    /// 任务的错误不会终止 Prelude, 单独收集而不混入 Prelude 结果.
    /// 已由 `@Join` 观察的失败不再重复报告.
    /// 观察标记与句柄共享, 句柄释放后仍能正确过滤.
    #[must_use]
    pub fn take_task_errors(&mut self) -> Vec<Error> {
        self.handle.take_task_errors()
    }

    /// 调度器主循环: Prelude 与任务按预算轮转.
    fn loop_run(&mut self) -> Result<Value, Error> {
        loop {
            self.coordinator.drain_events();
            self.coordinator.fire_timers();
            self.coordinator.fire_send_timers();

            if self.coordinator.program_finished() {
                return self
                    .coordinator
                    .take_program_result()
                    .unwrap_or_else(|| Err(Error::internal("程序结局丢失")));
            }

            self.maybe_collect_cycles();

            if self.coordinator.prelude_ready() {
                self.coordinator.run_prelude();
                continue;
            }

            if self.coordinator.run_next() {
                continue;
            }

            let has_io = self.coordinator.has_io_waiters();
            let has_timers =
                self.coordinator.has_timers() || self.coordinator.has_send_timers();
            let has_events = self.coordinator.has_pending_events();
            if !has_io && !has_timers && !has_events {
                return Err(Error::runtime(ErrorKind::Deadlock, None));
            }
            self.coordinator.wait_for_next_event(None);
        }
    }
}

/// Prelude 全局环境快照; 持有回滚用的环境与对应的根作用域.
pub struct GlobalsCheckpoint {
    env: Env,
    /// 快照值在回滚前只由本对象持有; 守卫使其闭包捕获在收集时存活.
    root: RootGuard,
}

/// 一组额外根的守卫; 释放时自动注销.
pub struct RootGuard {
    roots: Arc<Mutex<RootEntries>>,
    /// 登记编号; 空根集合不登记.
    id: Option<u64>,
}

impl Drop for RootGuard {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            self.roots.lock().retain(|(entry, _)| *entry != id);
        }
    }
}

#[cfg(test)]
mod tests;
