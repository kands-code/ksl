//! 运行时协调器.
//!
//! 持有 Prelude, 任务表, 就绪队列, 定时器与等待表.
//! 事件经共享事件队列回到调度循环; 协调器在调用线程上协作推进用户代码.

use std::collections::{HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, TryRecvError};
use ksl_base::source::Span;
use ksl_diagnostics::error::{ErrorKind, RuntimeError as Error};
use ksl_io::timer_heap::TimerHeap;
use ksl_value::value::{
    Env, ExitReason, TaskHandle, TaskResult, Value, join_result_value, option_none, option_some,
};
use parking_lot::Mutex;

use self::join::JoinWaiter;
use self::send_timers::SendTimer;
use self::timers::TimerKind;
use super::ingress::{Ingress, SchedulerHandle, SpawnRequest};
use crate::runtime::event::{Event, TaskId};
use crate::runtime::gc::Marker;
use crate::runtime::machine::{
    Effect, EffectResult, Machine, MachineRuntime, RunOutcome, Wait,
};

/// Prelude 的固定编号; 任务编号从 1 开始.
const PRELUDE_ID: u64 = 0;

mod effects;
mod join;
mod send_timers;
mod timers;

/// Prelude 的调度状态; 机器在两次输入之间保留.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreludeState {
    Ready,
    Waiting,
    /// 没有待执行的输入.
    Idle,
}

/// Prelude: 模块顶层语句, `@Main` 与交互输入; 持有固定的根任务句柄.
struct PreludeTask {
    machine: Machine,
    state: PreludeState,
}

/// 任务的调度状态.
///
/// 推进期间机器由 `run_task` 的局部变量持有; 任务状态只描述调度归属.
enum TaskState {
    Ready(Machine),
    /// 等待事件; 已在等待表或定时器中登记, 等待原因由机器的控制状态给出.
    Waiting(Machine),
}

impl TaskState {
    fn machine(&self) -> &Machine {
        match self {
            Self::Ready(machine) | Self::Waiting(machine) => machine,
        }
    }

    fn machine_mut(&mut self) -> &mut Machine {
        match self {
            Self::Ready(machine) | Self::Waiting(machine) => machine,
        }
    }

    fn into_machine(self) -> Machine {
        match self {
            Self::Ready(machine) | Self::Waiting(machine) => machine,
        }
    }
}

/// 一个任务的执行状态.
struct RuntimeTask {
    handle: Arc<TaskHandle>,
    /// 任务在表中时为 None 表示已终止, 机器已释放; 推进期间任务离开任务表, 状态暂时为空.
    state: Option<TaskState>,
}

impl RuntimeTask {
    fn state(&self) -> &TaskState {
        self.state.as_ref().expect("已终止的任务没有执行状态")
    }

    fn state_mut(&mut self) -> &mut TaskState {
        self.state.as_mut().expect("已终止的任务没有执行状态")
    }

    fn machine(&self) -> &Machine {
        self.state().machine()
    }

    fn machine_mut(&mut self) -> &mut Machine {
        self.state_mut().machine_mut()
    }

    /// 取走机器; 任务暂时没有执行状态.
    fn take_machine(&mut self) -> Machine {
        self.state
            .take()
            .expect("已终止的任务没有执行状态")
            .into_machine()
    }

    fn is_ready(&self) -> bool {
        matches!(self.state, Some(TaskState::Ready(_)))
    }

    fn is_waiting(&self) -> bool {
        matches!(self.state, Some(TaskState::Waiting(_)))
    }

    /// 当前等待原因; 未处于等待时为 None.
    fn wait(&self) -> Option<&Wait> {
        self.machine().wait()
    }

    /// 回到就绪; 只由推进结束与唤醒使用.
    fn mark_ready(&mut self) {
        let machine = self.take_machine();
        self.state = Some(TaskState::Ready(machine));
    }

    /// 进入等待; 等待登记由调用方完成.
    fn mark_waiting(&mut self) {
        let machine = self.take_machine();
        self.state = Some(TaskState::Waiting(machine));
    }

    fn finish(&mut self) {
        self.state = None;
    }
}

/// 协调器持有的全部任务状态.
pub(super) struct Coordinator {
    handle: SchedulerHandle,
    ingress: Arc<Mutex<Ingress>>,
    /// 协调器收件箱; 跨线程完成与唤醒都经此入队.
    inbox: Receiver<Event>,
    /// Prelude; 模块顶层, `@Main` 与交互输入复用同一台机器.
    prelude: PreludeTask,
    /// Prelude 的任务句柄; 顶层启动的任务以它为父任务.
    prelude_handle: Arc<TaskHandle>,
    /// 任务表; 就绪, 等待与已终止的任务按编号登记.
    tasks: HashMap<TaskId, RuntimeTask>,
    /// 正在推进的任务句柄; 该任务此刻不在 `tasks` 中.
    running: Option<Arc<TaskHandle>>,
    ready: VecDeque<TaskId>,
    io_waiters: HashMap<u64, TaskId>,
    /// 任务等待超时堆; 每个任务至多一个活动定时器.
    timers: TimerHeap<TaskId, TimerKind>,
    /// 指令预算; 测试可动态调小.
    slice_budget: Arc<AtomicUsize>,
    /// 图形服务; 缺失时副作用图形函数报错.
    graphics: Option<Arc<ksl_graphics::GraphicsService>>,
    /// 音频服务; 缺失时音频函数报错.
    audio: Option<Arc<ksl_audio::AudioService>>,
    /// 当前程序的根任务编号; 固定为 Prelude.
    root: Option<TaskId>,
    /// 当前程序的结局; 由 Prelude 写入.
    program_result: Option<Result<Value, Error>>,
    /// 是否处于交互会话; 决定 Detach 任务能否读标准输入.
    repl_mode: bool,
    /// 当前执行作用域编号; 每次输入, 加载或运行递增.
    execution_scope: u64,
    next_scope: u64,
    next_id: u64,
    /// 目标终止时等待 Join 的任务; 键是目标编号.
    join_waiters: HashMap<u64, Vec<JoinWaiter>>,
    next_timer: u64,
    /// 延迟投递定时器; 取消或目标终止后条目惰性失效.
    pub(super) send_timers: TimerHeap<u64, SendTimer>,
}

impl Coordinator {
    pub(super) fn new(
        handle: SchedulerHandle,
        ingress: Arc<Mutex<Ingress>>,
        inbox: Receiver<Event>,
        slice_budget: Arc<AtomicUsize>,
    ) -> Self {
        let mut main_machine = Machine::new();
        main_machine.set_gc(Arc::clone(handle.registry()));
        main_machine.set_runtime(Arc::clone(handle.io()), handle.events_sender().clone());
        Self {
            handle,
            ingress,
            inbox,
            prelude: PreludeTask {
                machine: main_machine,
                state: PreludeState::Idle,
            },
            prelude_handle: Arc::new(TaskHandle::new(PRELUDE_ID, None, false, 0)),
            tasks: HashMap::new(),
            running: None,
            ready: VecDeque::new(),
            io_waiters: HashMap::new(),
            timers: TimerHeap::new(),
            slice_budget,
            graphics: None,
            audio: None,
            root: None,
            program_result: None,
            repl_mode: false,
            execution_scope: 0,
            next_scope: 1,
            next_id: 1,
            join_waiters: HashMap::new(),
            next_timer: 1,
            send_timers: TimerHeap::new(),
        }
    }

    /// 设置图形服务; 同时更新 Prelude 与已登记任务.
    pub(super) fn set_graphics(
        &mut self,
        graphics: Option<Arc<ksl_graphics::GraphicsService>>,
    ) {
        self.prelude.machine.set_graphics(graphics.clone());
        for task in self.tasks.values_mut() {
            if let Some(state) = task.state.as_mut() {
                state.machine_mut().set_graphics(graphics.clone());
            }
        }
        self.graphics = graphics;
    }

    /// 设置音频服务; 同时更新 Prelude 与已登记任务.
    pub(super) fn set_audio(&mut self, audio: Option<Arc<ksl_audio::AudioService>>) {
        self.prelude.machine.set_audio(audio.clone());
        for task in self.tasks.values_mut() {
            if let Some(state) = task.state.as_mut() {
                state.machine_mut().set_audio(audio.clone());
            }
        }
        self.audio = audio;
    }

    /// 设置是否处于交互会话.
    pub(super) fn set_repl_mode(&mut self, repl: bool) {
        self.repl_mode = repl;
    }

    /// 开始一次执行作用域.
    pub(super) fn begin_execution_scope(&mut self) {
        self.execution_scope = self.next_scope;
        self.next_scope += 1;
    }

    /// 当前执行作用域编号.
    pub(super) fn execution_scope(&self) -> u64 {
        self.execution_scope
    }

    /// 模块初始化标记; 之后启动的直接子任务属于本次模块初始化.
    pub(super) fn module_init_mark(&self) -> u64 {
        self.next_id
    }

    /// 调整单次调度的指令预算; 供测试缩小规模.
    #[cfg(test)]
    pub(super) fn set_slice_budget(&self, budget: usize) {
        self.slice_budget.store(budget, Ordering::Relaxed);
    }

    /// 注入 Prelude 的命令行参数.
    pub(super) fn set_args(&mut self, args: Value) {
        self.prelude.machine.set_args(args);
    }

    /// 替换 Prelude 的全局环境.
    pub(super) fn set_globals(&mut self, env: Env) {
        self.prelude.machine.set_globals(env);
    }

    #[must_use]
    pub(super) fn globals(&self) -> &Env {
        self.prelude.machine.globals()
    }

    /// 以执行视图启动 Prelude, 标记为就绪.
    pub(super) fn start_linear(&mut self, program: ksl_plan::Program, execution: bool) {
        self.prelude.machine.start_linear(program, execution);
        self.prelude.state = PreludeState::Ready;
        self.root = Some(PRELUDE_ID);
        self.program_result = None;
    }

    #[must_use]
    pub(super) fn prelude_ready(&self) -> bool {
        self.prelude.state == PreludeState::Ready
    }

    /// 推进一次 Prelude 片段.
    pub(super) fn run_prelude(&mut self) {
        let budget = self.slice_budget();
        let outcome = run_slice(&mut self.prelude.machine, budget);
        self.handle_prelude_outcome(outcome);
    }

    /// 推进一个就绪任务; 没有就绪任务时返回 false.
    pub(super) fn run_next(&mut self) -> bool {
        let Some(id) = self.ready.pop_front() else {
            return false;
        };
        self.run_task(id);
        true
    }

    /// 按 Prelude 片段结局推进.
    fn handle_prelude_outcome(&mut self, outcome: Result<RunOutcome, Error>) {
        match outcome {
            Ok(RunOutcome::Finished(value)) => {
                self.set_program_result(Ok(value));
                self.prelude.state = PreludeState::Idle;
            },
            Ok(RunOutcome::Effect(effect)) => {
                let handle = Arc::clone(&self.prelude_handle);
                match self.apply_effect(Some(&handle), PRELUDE_ID, effect) {
                    EffectResult::Resume(value) => {
                        self.prelude.machine.resume(value);
                        self.prelude.state = PreludeState::Ready;
                    },
                    EffectResult::Park(wait) => self.prelude_wait(wait),
                }
            },
            Ok(RunOutcome::Yield) => self.prelude.state = PreludeState::Ready,
            Ok(RunOutcome::Suspended(wait)) => self.prelude_wait(wait),
            Err(error) => {
                self.set_program_result(Err(error));
                self.prelude.state = PreludeState::Idle;
            },
        }
    }

    /// Prelude 可等待 I/O, Join, Channel 与 Sleep.
    fn prelude_wait(&mut self, wait: Wait) {
        match wait {
            wait @ Wait::Io { op_id, .. } => {
                self.io_waiters.insert(op_id, PRELUDE_ID);
                self.prelude.machine.park(wait);
                self.prelude.state = PreludeState::Waiting;
            },
            Wait::Join { target, span } => {
                if let Some(value) = self.wait_join(&target, PRELUDE_ID) {
                    target.mark_observed();
                    self.prelude.machine.resume(value);
                    self.prelude.state = PreludeState::Ready;
                    return;
                }
                self.prelude.machine.park(Wait::Join { target, span });
                self.prelude.state = PreludeState::Waiting;
            },
            Wait::ReceiveChannel {
                receiver,
                timeout,
                span,
            } => {
                receiver.handle().register_waiter(PRELUDE_ID);
                if receiver.handle().has_message() {
                    receiver.handle().remove_waiter(PRELUDE_ID);
                    self.prelude.machine.park(Wait::ReceiveChannel {
                        receiver,
                        timeout,
                        span,
                    });
                    self.prelude.machine.retry_receive_channel();
                    self.prelude.state = PreludeState::Ready;
                    return;
                }
                if let Some(millis) = timeout
                    && millis > 0
                    && let Err(error) =
                        self.add_timer(millis, PRELUDE_ID, TimerKind::ReceiveChannel, span)
                {
                    receiver.handle().remove_waiter(PRELUDE_ID);
                    self.prelude.machine.resume_error(error);
                    self.prelude.state = PreludeState::Ready;
                    return;
                }
                self.prelude.machine.park(Wait::ReceiveChannel {
                    receiver,
                    timeout,
                    span,
                });
                self.prelude.state = PreludeState::Waiting;
            },
            Wait::Sleep { millis, span } => {
                if millis > 0 {
                    if let Err(error) =
                        self.add_timer(millis, PRELUDE_ID, TimerKind::Sleep, span)
                    {
                        self.prelude.machine.resume_error(error);
                        self.prelude.state = PreludeState::Ready;
                        return;
                    }
                } else {
                    self.prelude.machine.resume(Value::Nil);
                    self.prelude.state = PreludeState::Ready;
                    return;
                }
                self.prelude.machine.park(Wait::Sleep { millis, span });
                self.prelude.state = PreludeState::Waiting;
            },
        }
    }

    /// 在调度线程推进一个任务; 推进期间任务离开任务表.
    fn run_task(&mut self, id: TaskId) {
        let Some(mut task) = self.tasks.remove(&id) else {
            return;
        };
        if !task.is_ready() {
            self.tasks.insert(id, task);
            return;
        }
        if task.handle.cancel_requested() {
            self.finish_task(task, &Err(ExitReason::Cancelled));
            return;
        }
        let mut machine = task.take_machine();
        self.running = Some(Arc::clone(&task.handle));
        let budget = self.slice_budget();
        let outcome = run_slice(&mut machine, budget);
        task.state = Some(TaskState::Ready(machine));
        self.handle_task_outcome(id, task, outcome);
        self.running = None;
    }

    pub(super) fn take_program_result(&mut self) -> Option<Result<Value, Error>> {
        self.program_result.take()
    }

    /// 取消 Prelude 等待中的 I/O 并清空任务状态.
    pub(super) fn clear_prelude(&mut self) {
        if let Some(Wait::Io { op_id, .. }) = self.prelude.machine.wait() {
            self.handle.cancel_io(*op_id);
        }
        self.prelude.state = PreludeState::Idle;
        if self.root == Some(PRELUDE_ID) {
            self.root = None;
        }
        self.program_result = None;
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// 以可调用值启动任务.
    fn spawn_task(
        &mut self,
        parent: Option<&Arc<TaskHandle>>,
        function: Value,
        args: Vec<Value>,
    ) -> Value {
        // 执行上下文跟随父任务; 作用域按启动时刻记录, 失败清理只影响本次执行启动的任务.
        let (execution, scope) = match parent {
            Some(handle) if handle.id == PRELUDE_ID => {
                (self.prelude.machine.is_execution(), self.execution_scope)
            },
            Some(handle) => (handle.execution(), self.execution_scope),
            None => (false, self.execution_scope),
        };
        let id = self.alloc_id();
        let parent_handle = parent.cloned();
        let handle = Arc::new(TaskHandle::new(id, parent_handle.clone(), execution, scope));
        self.handle.registry().register_task(&handle);
        if let Some(parent) = &parent_handle {
            parent.add_child(id);
        }
        self.start_spawn(SpawnRequest {
            handle: Arc::clone(&handle),
            function,
            args,
            execution,
        });
        Value::Task(handle)
    }

    pub(super) fn has_io_waiters(&self) -> bool {
        !self.io_waiters.is_empty()
    }

    pub(super) fn has_timers(&self) -> bool {
        !self.timers.is_empty()
    }

    /// 遍历协调器状态中的运行时值; 环回收根标记用.
    pub(super) fn trace(&self, marker: &mut Marker) {
        marker.mark_task(&self.prelude_handle);
        self.prelude.machine.trace(marker);
        for task in self.tasks.values() {
            if let Some(state) = &task.state {
                state.machine().trace(marker);
            }
            marker.mark_task(&task.handle);
        }
        if let Some(Ok(value)) = &self.program_result {
            marker.mark_value(value);
        }
        for timer in self.send_timers.values() {
            marker.mark_value(&timer.message);
            marker.mark_channel(timer.sender.handle());
        }
    }

    /// 处理收件箱中的全部待处理事件.
    pub(super) fn drain_events(&mut self) {
        loop {
            match self.inbox.try_recv() {
                Ok(event) => self.handle_event(event),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
    }

    fn handle_event(&mut self, event: Event) {
        match event {
            Event::Io {
                task,
                op_id,
                result,
            } => self.deliver_io(task, op_id, result),
            Event::ChannelWake { target, channel } => self.wake_channel(target, &channel),
        }
    }

    pub(super) fn set_program_result(&mut self, result: Result<Value, Error>) {
        // 首个结局生效; 运行中的任务随后返回的结果不覆盖程序结局.
        if self.program_result.is_none() {
            self.program_result = Some(result);
        }
    }

    /// 当前程序是否已有结局.
    pub(super) fn program_finished(&self) -> bool {
        self.program_result.is_some()
    }

    fn start_spawn(&mut self, request: super::ingress::SpawnRequest) {
        let id = request.handle.id;
        // 父任务可能在子任务被调度前就已终止, 或子任务已被取消.
        // 这两种情况下都不再启动子任务.
        let parent_finished = request
            .handle
            .parent_handle()
            .is_some_and(|parent| parent.is_finished());
        if request.handle.cancel_requested() || parent_finished {
            self.finish_pending(&request.handle, ExitReason::Cancelled);
            return;
        }
        let cli_args = self.ingress.lock().args.clone();
        let started = Machine::start_task(
            request.function,
            request.args,
            cli_args,
            request.execution,
            MachineRuntime {
                gc: Arc::clone(self.handle.registry()),
                io: Arc::clone(self.handle.io()),
                graphics: self.graphics.clone(),
                audio: self.audio.clone(),
                events: self.handle.events_sender().clone(),
                task_id: id,
            },
        );
        match started {
            Ok(machine) => {
                self.tasks.insert(
                    id,
                    RuntimeTask {
                        handle: request.handle,
                        state: Some(TaskState::Ready(machine)),
                    },
                );
                self.ready.push_back(id);
            },
            Err(error) => {
                let (reason, report) = settle_failure(&error);
                if report {
                    self.ingress
                        .lock()
                        .task_errors
                        .push((request.handle.observation_flag(), error));
                }
                self.finish_pending(&request.handle, reason);
            },
        }
    }

    fn deliver_io(&mut self, task: TaskId, op_id: u64, result: Result<Value, Error>) {
        if self.io_waiters.remove(&op_id) != Some(task) {
            return;
        }
        if task == PRELUDE_ID {
            self.clear_wait(PRELUDE_ID);
            match result {
                Ok(value) => self.prelude.machine.resume(value),
                Err(error) => self.prelude.machine.resume_error(error),
            }
            self.prelude.state = PreludeState::Ready;
            return;
        }
        match result {
            Ok(value) => self.resume_task(task, value),
            Err(error) => self.fail_task(task, error),
        }
    }

    /// 按片段结局推进任务.
    fn handle_task_outcome(
        &mut self,
        id: u64,
        mut task: RuntimeTask,
        outcome: Result<RunOutcome, Error>,
    ) {
        match outcome {
            Ok(RunOutcome::Finished(value)) => {
                self.finish_task(task, &Ok(value));
            },
            Ok(RunOutcome::Effect(effect)) => {
                match self.apply_effect(Some(&task.handle), id, effect) {
                    EffectResult::Resume(value) => {
                        task.machine_mut().resume(value);
                        self.requeue(id, task);
                    },
                    EffectResult::Park(wait) => self.task_wait(id, task, wait),
                }
            },
            Ok(RunOutcome::Yield) => self.after_yield(id, task),
            Ok(RunOutcome::Suspended(wait)) => {
                if task.handle.cancel_requested() {
                    self.finish_task(task, &Err(ExitReason::Cancelled));
                } else {
                    self.task_wait(id, task, wait);
                }
            },
            Err(error) => {
                let (reason, report) = settle_failure(&error);
                if report {
                    self.ingress
                        .lock()
                        .task_errors
                        .push((task.handle.observation_flag(), error));
                }
                self.finish_task(task, &Err(reason));
            },
        }
    }

    /// 让出片段后的统一处理; 预算耗尽与任务让出共用.
    fn after_yield(&mut self, id: u64, task: RuntimeTask) {
        if task.handle.cancel_requested() {
            self.finish_task(task, &Err(ExitReason::Cancelled));
        } else {
            self.requeue(id, task);
        }
    }

    /// 把任务放回就绪队列; 状态与等待登记在同一处更新.
    fn requeue(&mut self, id: u64, mut task: RuntimeTask) {
        task.mark_ready();
        self.tasks.insert(id, task);
        self.ready.push_back(id);
    }

    /// 当前任务数; 供测试检查清理结果.
    #[cfg(test)]
    pub(super) fn task_count(&self) -> usize {
        self.tasks.len()
    }

    /// 当前片段的指令预算.
    pub(super) fn slice_budget(&self) -> usize {
        self.slice_budget.load(Ordering::Relaxed)
    }

    /// 收件箱是否还有未处理事件.
    #[must_use]
    pub(super) fn has_pending_events(&self) -> bool {
        !self.inbox.is_empty()
    }

    /// 最近的定时器截止时刻; 等待完成时用作超时.
    pub(super) fn next_deadline(&mut self) -> Option<Instant> {
        let send = self.next_send_deadline();
        self.timers.next_deadline().into_iter().chain(send).min()
    }

    fn task_wait(&mut self, id: u64, mut task: RuntimeTask, wait: Wait) {
        match wait {
            Wait::Join { target, span } => {
                if id == target.id {
                    task.machine_mut()
                        .resume_error(Error::runtime(ErrorKind::JoinSelf, Some(span)));
                    self.requeue(id, task);
                    return;
                }
                if let Some(value) = self.wait_join(&target, id) {
                    // 结果已交付给等待者, 该失败才算被观察.
                    target.mark_observed();
                    task.machine_mut().resume(value);
                    self.requeue(id, task);
                } else {
                    task.machine_mut().park(Wait::Join { target, span });
                    task.mark_waiting();
                    self.tasks.insert(id, task);
                }
            },
            Wait::ReceiveChannel {
                receiver,
                timeout,
                span,
            } => {
                // 先登记再复查, 避免发送方在登记前看到空等待队列.
                receiver.handle().register_waiter(id);
                if receiver.handle().has_message() {
                    receiver.handle().remove_waiter(id);
                    task.machine_mut().park(Wait::ReceiveChannel {
                        receiver,
                        timeout,
                        span,
                    });
                    task.machine_mut().retry_receive_channel();
                    self.requeue(id, task);
                    return;
                }
                if let Some(millis) = timeout
                    && millis > 0
                    && let Err(error) =
                        self.add_timer(millis, id, TimerKind::ReceiveChannel, span)
                {
                    receiver.handle().remove_waiter(id);
                    task.machine_mut().resume_error(error);
                    self.requeue(id, task);
                    return;
                }
                task.machine_mut().park(Wait::ReceiveChannel {
                    receiver,
                    timeout,
                    span,
                });
                task.mark_waiting();
                self.tasks.insert(id, task);
            },
            wait @ Wait::Io { op_id, .. } => {
                self.io_waiters.insert(op_id, id);
                task.machine_mut().park(wait);
                task.mark_waiting();
                self.tasks.insert(id, task);
            },
            Wait::Sleep { millis, span } => {
                if millis > 0 {
                    if let Err(error) = self.add_timer(millis, id, TimerKind::Sleep, span) {
                        task.machine_mut().resume_error(error);
                        self.requeue(id, task);
                        return;
                    }
                } else {
                    task.machine_mut().resume(Value::Nil);
                    self.requeue(id, task);
                    return;
                }
                task.machine_mut().park(Wait::Sleep { millis, span });
                task.mark_waiting();
                self.tasks.insert(id, task);
            },
        }
    }

    fn resume_task(&mut self, id: u64, value: Value) {
        if id == PRELUDE_ID {
            self.clear_wait(PRELUDE_ID);
            self.prelude.machine.resume(value);
            self.prelude.state = PreludeState::Ready;
            return;
        }
        if let Some(mut task) = self.tasks.remove(&id) {
            self.clear_wait(id);
            task.machine_mut().resume(value);
            self.requeue(id, task);
        }
    }

    fn fail_task(&mut self, id: u64, error: Error) {
        if id == PRELUDE_ID {
            self.clear_wait(PRELUDE_ID);
            self.prelude.machine.resume_error(error);
            self.prelude.state = PreludeState::Ready;
            return;
        }
        if let Some(mut task) = self.tasks.remove(&id) {
            self.clear_wait(id);
            task.machine_mut().resume_error(error);
            self.requeue(id, task);
        }
    }

    /// 结束一个任务并清理其子任务; 先释放机器, 再把结局写入句柄.
    fn finish_task(&mut self, task: RuntimeTask, result: &TaskResult) {
        let children = self.settle_task(task, result);
        self.kill_tasks(children);
    }

    /// 释放任务机器并记录结局, 返回待终止的子任务编号.
    fn settle_task(&mut self, mut task: RuntimeTask, result: &TaskResult) -> Vec<u64> {
        let channel = task.wait().and_then(|wait| match wait {
            Wait::ReceiveChannel { receiver, .. } => Some(Arc::clone(receiver.handle())),
            _ => None,
        });
        if let Some(channel) = channel {
            channel.remove_waiter(task.handle.id);
        }
        task.finish();
        self.finish_handle(&task, result)
    }

    fn finish_handle(&mut self, task: &RuntimeTask, result: &TaskResult) -> Vec<u64> {
        let handle = Arc::clone(&task.handle);
        if !handle.finish(result.clone()) {
            return Vec::new();
        }
        self.announce_finished(&handle, result)
    }

    /// 记录任务已终止并唤醒等待者, 返回仍需终止的子任务.
    fn announce_finished(&mut self, handle: &Arc<TaskHandle>, result: &TaskResult) -> Vec<u64> {
        let id = handle.id;
        // 已终止的子任务不再需要父句柄代为清理.
        handle.detach_from_parent();
        self.clear_wait(id);
        self.handle
            .release_terminal_holder(ksl_io::terminal::state::RawModeHolder::Task(id));
        let waiters: Vec<_> = self
            .take_join_waiters(id)
            .into_iter()
            .filter(|waiter| waiter.task == PRELUDE_ID || self.tasks.contains_key(&waiter.task))
            .collect();
        if !waiters.is_empty() {
            // 至少一个等待者实际取得结果, 该失败才算被观察.
            handle.mark_observed();
            let value = join_result_value(result);
            for waiter in waiters {
                self.resume_task(waiter.task, value.clone());
            }
        }
        handle.take_children()
    }

    /// 把尚未启动的任务直接置为终止, 并唤醒可能在 Join 它的任务.
    fn finish_pending(&mut self, handle: &Arc<TaskHandle>, reason: ExitReason) {
        let result = Err(reason);
        if handle.finish(result.clone()) {
            let children = self.announce_finished(handle, &result);
            self.kill_tasks(children);
        }
    }

    fn kill_task(&mut self, id: u64) -> Vec<u64> {
        if id == PRELUDE_ID {
            return Vec::new();
        }
        let Some(task) = self.tasks.remove(&id) else {
            // 正在推进的任务尚未回到任务表; 只登记终止请求, 由下一个让出点结算.
            if let Some(handle) = &self.running
                && handle.id == id
            {
                handle.request_cancel();
            }
            return Vec::new();
        };
        task.handle.request_cancel();
        if let Some(Wait::Io { op_id, .. }) = task.wait() {
            self.handle.cancel_io(*op_id);
            self.io_waiters.remove(op_id);
        }
        self.settle_task(task, &Err(ExitReason::Cancelled))
    }

    /// 迭代终止一批任务及其子树; 显式栈, 不递归深树.
    fn kill_tasks(&mut self, roots: impl IntoIterator<Item = u64>) {
        let mut pending: Vec<u64> = roots.into_iter().collect();
        pending.reverse();
        while let Some(id) = pending.pop() {
            let children = self.kill_task(id);
            pending.extend(children.into_iter().rev());
        }
    }

    /// 取消 Prelude 直接启动且未脱离的任务.
    pub(super) fn kill_prelude_children(&mut self) {
        let children = self.prelude_handle.take_children();
        self.kill_tasks(children);
    }

    /// 取消指定标记之后启动的 Prelude 直接子任务.
    pub(super) fn kill_prelude_children_since(&mut self, mark: u64) {
        let children = self.prelude_handle.take_children_since(mark);
        self.kill_tasks(children);
    }

    /// 取消当前执行作用域启动的全部任务与定时器, 包括已 Detach 的任务.
    pub(super) fn kill_execution_scope(&mut self) {
        let scope = self.execution_scope;
        let ids: Vec<u64> = self
            .tasks
            .values()
            .filter(|task| task.handle.scope() == scope)
            .map(|task| task.handle.id)
            .collect();
        self.kill_tasks(ids);
        self.send_timers.retain(|_, timer| timer.scope != scope);
    }

    /// 终止全部任务并清空调度状态; 调度器关闭时调用.
    pub(super) fn kill_all(&mut self) {
        let ids: Vec<u64> = self.tasks.keys().copied().collect();
        self.kill_tasks(ids);
        self.tasks.clear();
        self.ready.clear();
        self.timers.clear();
        self.io_waiters.clear();
        self.join_waiters.clear();
        self.send_timers.clear();
        self.root = None;
        self.program_result = None;
    }

    /// 发送方投递 Channel 消息后唤醒目标.
    fn wake_channel(&mut self, target: u64, channel: &Arc<ksl_value::value::ChannelHandle>) {
        if target == PRELUDE_ID {
            let retry = match self.prelude.machine.wait() {
                Some(Wait::ReceiveChannel {
                    receiver: waiting, ..
                }) => {
                    Arc::ptr_eq(waiting.handle(), channel)
                        && self.prelude.machine.retry_receive_channel()
                },
                _ => false,
            };
            if retry {
                self.clear_wait(PRELUDE_ID);
                self.prelude.state = PreludeState::Ready;
            }
            return;
        }
        {
            let Some(task) = self.tasks.get_mut(&target) else {
                return;
            };
            if !task.is_waiting() {
                return;
            }
            let retry = match task.wait() {
                Some(Wait::ReceiveChannel {
                    receiver: waiting, ..
                }) => {
                    Arc::ptr_eq(waiting.handle(), channel)
                        && task.machine_mut().retry_receive_channel()
                },
                _ => false,
            };
            if !retry {
                return;
            }
            task.mark_ready();
        }
        self.clear_wait(target);
        self.ready.push_back(target);
    }

    /// 清除一个任务的等待登记; 定时器条目留在堆中延迟清理.
    pub(super) fn clear_wait(&mut self, task: u64) {
        self.timers.remove(&task);
        self.remove_join_waiter(task);
        let channel = if task == PRELUDE_ID {
            match self.prelude.machine.wait() {
                Some(Wait::ReceiveChannel { receiver, .. }) => {
                    Some(Arc::clone(receiver.handle()))
                },
                _ => None,
            }
        } else {
            self.tasks
                .get(&task)
                .and_then(|task| task.wait())
                .and_then(|wait| match wait {
                    Wait::ReceiveChannel { receiver, .. } => {
                        Some(Arc::clone(receiver.handle()))
                    },
                    _ => None,
                })
        };
        if let Some(channel) = channel {
            channel.remove_waiter(task);
        }
    }

    /// 等待事件或最近的截止时刻.
    ///
    /// 超时取任务定时堆, 延迟投递堆与 `cap` 的最小值; 三者都不存在时阻塞到事件到达.
    /// `cap` 是调用方给出的等待上限.
    pub(super) fn wait_for_next_event(&mut self, cap: Option<Duration>) {
        let deadline = self.next_deadline().map(|deadline| {
            let now = Instant::now();
            deadline.saturating_duration_since(now)
        });
        let timeout = match (deadline, cap) {
            (Some(deadline), Some(cap)) => Some(deadline.min(cap)),
            (deadline, cap) => deadline.or(cap),
        };
        let Some(timeout) = timeout else {
            if let Ok(event) = self.inbox.recv() {
                self.handle_event(event);
            }
            return;
        };
        if !timeout.is_zero()
            && let Ok(event) = self.inbox.recv_timeout(timeout)
        {
            // 超时与事件到达同等对待; 到达的事件在此直接处理.
            self.handle_event(event);
        }
    }
}

/// 推进一个执行片段.
///
/// 片段内的 panic 转为内部错误.
/// panic 后机器的控制状态不可信, 调用方只按失败结束该任务, 不再继续推进.
fn run_slice(machine: &mut Machine, budget: usize) -> Result<RunOutcome, Error> {
    catch_unwind(AssertUnwindSafe(|| machine.run_budget(budget))).unwrap_or_else(|payload| {
        Err(Error::internal(format!(
            "片段 panic: {}",
            ksl_value::panic::message(payload.as_ref())
        )))
    })
}

/// 失败任务的结算: 退出原因与是否作为未观察错误上报.
///
/// 输出流已关闭时下游已不在: 该失败按终止结算, 也不上报.
fn settle_failure(error: &Error) -> (ExitReason, bool) {
    let reason = match error {
        Error::Runtime(error) => ExitReason::Failed {
            message: error.title(),
        },
        Error::Exit(code) => ExitReason::Failed {
            message: format!("Exit {code}"),
        },
        Error::BrokenPipe => ExitReason::Cancelled,
    };
    (reason, !matches!(error, Error::BrokenPipe))
}
