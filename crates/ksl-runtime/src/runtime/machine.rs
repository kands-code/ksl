//! 执行线性 CPS IR 的抽象机.
//!
//! 控制状态是基本块, 指令下标, 槽位与捕获; 函数返回走续延帧,
//! 任务与 I/O 挂起即保存该状态. 列表, Option 与容器过滤等高阶操作沿用续延帧,
//! 不依赖 Rust 原生栈.

use std::sync::Arc;

use crossbeam_channel::Sender;
use ksl_io::io::IoRuntime;
use ksl_plan::OptionPrim;

use super::event::Event;
use super::gc::{GcRegistry, Marker};

mod collection;
mod effect;
mod eval;
mod linear;
mod list;
mod operand;
mod option;
mod prim;
mod scalar;
mod state;
mod stdio;
mod timer;

pub(crate) use effect::{Effect, EffectResult};
use eval::describe;
use ksl_base::source::Span;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::{Env, Value, option_some, result_ok};
use prim::PrimArgs;
use state::{
    Control, DictFilterLoop, Kont, LinearFrame, LinearState, ListLoop, ListResume, Live,
    SetFilterLoop, SortLoop,
};
pub(crate) use state::{RunOutcome, Wait};

use crate::builtin;

enum StepResult {
    Continue,
    Yield,
    Finished(Value),
    Suspended(Wait),
    Effect(Effect),
}

/// 新任务的运行时服务.
pub(crate) struct MachineRuntime {
    pub(crate) gc: Arc<GcRegistry>,
    pub(crate) io: Arc<IoRuntime>,
    pub(crate) graphics: Option<Arc<ksl_graphics::GraphicsService>>,
    pub(crate) audio: Option<Arc<ksl_audio::AudioService>>,
    pub(crate) events: Sender<Event>,
    pub(crate) task_id: u64,
}

/// 线性 IR 抽象机: 持久化全局环境加当前执行状态.
pub struct Machine {
    globals: Env,
    /// 命令行参数列表; 整个值在任务之间共享.
    args: Value,
    control: Control,
    kont: Vec<Kont>,
    /// 线性续延帧; 与 `Kont::Linear` 一一对应, 栈式复用分配.
    linear_frames: Vec<LinearFrame>,
    gc: Arc<GcRegistry>,
    /// 槽位缓冲池: 基本块切换时回收复用.
    locals_pool: Vec<Vec<Value>>,
    /// 参数求值缓冲池: 块跳转与续延参数就地复用.
    value_buffers: Vec<Vec<Value>>,
    /// I/O 服务; `Print` 与 `Stdio` 写出直接调用, 缺失时报内部错误.
    io: Option<Arc<IoRuntime>>,
    /// 图形服务; 缺失时副作用图形函数报错, 纯函数不受影响.
    graphics: Option<Arc<ksl_graphics::GraphicsService>>,
    /// 音频服务; 缺失时音频函数报错.
    audio: Option<Arc<ksl_audio::AudioService>>,
    /// 当前任务编号; 图形上下文归属检查使用.
    task_id: u64,
    /// 协调器收件箱; 内联 Send 唤醒与效果提交使用.
    events: Option<Sender<Event>>,
    /// 当前执行的动态上下文; 模块初始化为 false, 执行上下文为 true.
    execution: bool,
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    /// 建立空抽象机.
    #[must_use]
    pub fn new() -> Self {
        Self {
            globals: Env::new(),
            args: Value::list(Vec::new()),
            control: Control::Halt,
            kont: Vec::new(),
            linear_frames: Vec::new(),
            gc: Arc::new(GcRegistry::new()),
            locals_pool: Vec::new(),
            value_buffers: Vec::new(),
            io: None,
            graphics: None,
            audio: None,
            task_id: 0,
            events: None,
            execution: false,
        }
    }

    pub(crate) fn set_gc(&mut self, gc: Arc<GcRegistry>) {
        self.gc = gc;
    }

    /// 附着机器可直接使用的运行时服务.
    pub(crate) fn set_runtime(&mut self, io: Arc<IoRuntime>, events: Sender<Event>) {
        self.io = Some(io);
        self.events = Some(events);
    }

    /// 附着图形服务.
    pub(crate) fn set_graphics(
        &mut self,
        graphics: Option<Arc<ksl_graphics::GraphicsService>>,
    ) {
        self.graphics = graphics;
    }

    /// 附着音频服务.
    pub(crate) fn set_audio(&mut self, audio: Option<Arc<ksl_audio::AudioService>>) {
        self.audio = audio;
    }

    /// 设置当前任务编号.
    pub(crate) fn set_task_id(&mut self, task_id: u64) {
        self.task_id = task_id;
    }

    fn notify(&self, event: Event) {
        if let Some(events) = &self.events {
            let _ = events.send(event);
        }
    }

    /// 恢复挂起的机器: 把挂起原语的结果交回续延.
    pub(crate) fn resume(&mut self, value: Value) {
        self.control = Control::Return(value);
    }

    /// 让挂起的机器以运行时错误结束.
    pub(crate) fn resume_error(&mut self, error: Error) {
        self.control = Control::Fail(error);
    }

    /// 保存挂起原因; 协调器登记定时器或 Join 等待后调用.
    pub(crate) fn park(&mut self, wait: Wait) {
        self.control = Control::Suspend(wait);
    }

    /// 当前挂起原因; 未挂起时为 None.
    #[must_use]
    pub(crate) fn wait(&self) -> Option<&Wait> {
        match &self.control {
            Control::Suspend(wait) => Some(wait),
            _ => None,
        }
    }

    /// 把 Channel 接收挂起改为重新检查.
    pub(crate) fn retry_receive_channel(&mut self) -> bool {
        let control = std::mem::replace(&mut self.control, Control::Halt);
        match control {
            Control::Suspend(Wait::ReceiveChannel {
                receiver,
                timeout,
                span,
            }) => {
                self.control = Control::RetryReceiveChannel {
                    receiver,
                    timeout,
                    span,
                };
                true
            },
            other => {
                self.control = other;
                false
            },
        }
    }

    /// 由可调用值创建任务机器.
    pub(crate) fn start_task(
        function: Value,
        args: Vec<Value>,
        cli_args: Value,
        execution: bool,
        runtime: MachineRuntime,
    ) -> Result<Self, Error> {
        let mut machine = Self::new();
        machine.args = cli_args;
        machine.set_gc(runtime.gc);
        machine.set_runtime(runtime.io, runtime.events);
        machine.set_graphics(runtime.graphics);
        machine.set_audio(runtime.audio);
        machine.set_task_id(runtime.task_id);
        machine.execution = execution;
        machine.apply_value(function, args, None)?;
        Ok(machine)
    }

    /// 注入命令行参数, `Args` 内置函数读取.
    pub fn set_args(&mut self, args: Value) {
        self.args = args;
    }

    /// 替换主任务环境; 模块加载与 REPL 导出重绑定使用.
    pub(crate) fn set_globals(&mut self, env: Env) {
        self.globals = env;
    }

    #[must_use]
    pub(crate) fn globals(&self) -> &Env {
        &self.globals
    }

    /// 以执行视图启动执行, 替换控制状态与续延帧.
    pub(crate) fn start_linear(&mut self, plan: ksl_plan::Program, execution: bool) {
        self.execution = execution;
        self.control = Control::Halt;
        self.kont.clear();
        self.linear_frames.clear();
        let ksl_plan::Program {
            functions,
            main,
            main_free_vars,
        } = plan;
        let captures = operand::capture_values(&self.globals, &main_free_vars);
        let entry = main.entry;
        let mut args = Vec::new();
        let state = self.enter_block(&main, entry, &mut args, captures, functions);
        self.control = Control::Run(main, state);
    }

    /// 按指令预算推进; 预算耗尽时保留控制状态供下次继续.
    ///
    /// 预算按 IR 指令与终止指令计数, 不按基本块计数.
    /// 超长基本块也会在预算边界让出.
    pub(crate) fn run_budget(&mut self, steps: usize) -> Result<RunOutcome, Error> {
        let gc = Arc::clone(&self.gc);
        let mut budget = steps;
        while budget > 0 {
            let result = self.step(&gc, &mut budget)?;
            match result {
                StepResult::Finished(value) => {
                    return Ok(RunOutcome::Finished(value));
                },
                StepResult::Suspended(wait) => return Ok(RunOutcome::Suspended(wait)),
                // 效果统一交回协调器, 当前片段到此结束.
                StepResult::Effect(effect) => return Ok(RunOutcome::Effect(effect)),
                StepResult::Yield | StepResult::Continue => {},
            }
        }
        Ok(RunOutcome::Yield)
    }

    fn step(&mut self, gc: &GcRegistry, budget: &mut usize) -> Result<StepResult, Error> {
        let control = std::mem::replace(&mut self.control, Control::Halt);
        match control {
            Control::Run(function, state) => {
                if self.run_linear(function, state, gc, budget)? {
                    return Ok(StepResult::Yield);
                }
            },
            Control::Return(value) => {
                // 返回续延帧也是一次控制推进, 计入预算.
                *budget = budget.saturating_sub(1);
                let Some(frame) = self.kont.pop() else {
                    return Ok(StepResult::Finished(value));
                };
                self.return_to(frame, value)?;
            },
            Control::Suspend(wait) => return Ok(StepResult::Suspended(wait)),
            Control::RetryReceiveChannel {
                receiver,
                timeout,
                span,
            } => self.receive_channel(receiver, timeout, span),
            Control::Effect(effect) => return Ok(StepResult::Effect(effect)),
            Control::Fail(error) => return Err(error),
            Control::Halt => return Err(Error::internal("抽象机已停止")),
        }
        Ok(StepResult::Continue)
    }

    fn return_to(&mut self, frame: Kont, value: Value) -> Result<(), Error> {
        match frame {
            Kont::Linear => {
                let frame = self.linear_frames.pop().expect("续延帧栈不一致");
                let LinearFrame {
                    function,
                    target,
                    live,
                    captures,
                    functions,
                } = frame;
                let state = self.enter_block_with_result(
                    &function,
                    target,
                    value,
                    live,
                    captures,
                    functions,
                );
                self.control = Control::Run(function, state);
            },
            Kont::ListLoop(frame) => self.list_loop_return(frame, value)?,
            Kont::Sort(frame) => self.sort_return(frame, &value)?,
            Kont::DictFilter(frame) => self.dict_filter_return(*frame, &value)?,
            Kont::SetFilter(frame) => self.set_filter_return(*frame, &value)?,
            Kont::OptionMap { op } => {
                let result = match op {
                    OptionPrim::OptionMap => option_some(value),
                    OptionPrim::OptionAndThen | OptionPrim::ResultAndThen => value,
                    OptionPrim::ResultMap => result_ok(value),
                    OptionPrim::IsSome
                    | OptionPrim::IsNone
                    | OptionPrim::IsOk
                    | OptionPrim::IsErr
                    | OptionPrim::ResultOrElse => {
                        return Err(Error::internal("非法的 Option 映射操作"));
                    },
                };
                self.control = Control::Return(result);
            },
        }
        Ok(())
    }

    fn apply_value(
        &mut self,
        callee: Value,
        mut args: Vec<Value>,
        span: Option<Span>,
    ) -> Result<(), Error> {
        let result = self.apply_value_inner(callee, &mut args, span);
        self.recycle_values(args);
        result
    }

    /// 调用可调用值; 实参缓冲由调用方回收.
    fn apply_value_inner(
        &mut self,
        callee: Value,
        args: &mut Vec<Value>,
        span: Option<Span>,
    ) -> Result<(), Error> {
        match callee {
            Value::Builtin(id) => match builtin::resolve(id) {
                builtin::Builtin::Constant => {
                    return Err(Error::internal("编译期常量不应进入运行时"));
                },
                builtin::Builtin::Io(builder) => {
                    let task = builder(args, span)?;
                    self.control = Control::Effect(Effect::SubmitIo { task });
                },
                _ => {
                    let value = self.invoke_synchronous(id, args, span)?;
                    self.control = Control::Return(value);
                },
            },
            Value::Closure(closure) => {
                if args.len() != closure.arity {
                    return Err(Error::internal("实参个数不符"));
                }
                let state = self.enter_block(
                    &closure.function,
                    closure.function.entry,
                    args,
                    closure.captures(),
                    Arc::clone(&closure.functions),
                );
                self.control = Control::Run(Arc::clone(&closure.function), state);
            },
            other => {
                return Err(Error::internal(format!(
                    "调用了不可调用的值: {}",
                    describe(&other)
                )));
            },
        }
        Ok(())
    }

    /// 调用同步内置函数; 实参已求值.
    fn invoke_synchronous(
        &mut self,
        id: builtin::BuiltinId,
        args: &[Value],
        span: Option<Span>,
    ) -> Result<Value, Error> {
        match builtin::resolve(id) {
            builtin::Builtin::Pure(function) => function(args, span),
            builtin::Builtin::Graphics(id) => {
                ksl_graphics::call(id, self.graphics.as_deref(), self.task_id, args, span)
            },
            builtin::Builtin::Audio(id) => {
                ksl_audio::call(id, self.audio.as_deref(), args, span)
            },
            builtin::Builtin::Args => Ok(self.args.clone()),
            builtin::Builtin::Print { error } => self.print_builtin(error, args),
            builtin::Builtin::WriteStdio { line } => self.write_stdio_builtin(line, args),
            builtin::Builtin::WriteBytesStdio => self.write_bytes_stdio_builtin(args),
            builtin::Builtin::FlushStdio => self.flush_stdio_builtin(args),
            builtin::Builtin::Constant | builtin::Builtin::Io(_) => {
                Err(Error::internal("内置函数不是同步调用"))
            },
        }
    }

    /// 当前是否为执行上下文.
    #[must_use]
    pub(crate) fn is_execution(&self) -> bool {
        self.execution
    }
}

impl Machine {
    /// 遍历抽象机持有的运行时值; 环回收根标记用.
    pub(crate) fn trace(&self, marker: &mut Marker) {
        marker.mark_env(&self.globals);
        self.control.trace(marker);
        for frame in &self.kont {
            frame.trace(marker);
        }
        for frame in &self.linear_frames {
            frame.live.for_each(&mut |value| marker.mark_value(value));
            marker.mark_captures(&frame.captures);
        }
    }
}

#[cfg(test)]
mod tests;
