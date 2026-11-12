//! 抽象机的执行状态, 续延帧与挂起原因.

use std::sync::Arc;

use ksl_base::source::Span;
use ksl_base::types::Type;
use ksl_catalog::ops::ListOpKind;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_plan::{BlockId, Function as LinearFunction, Functions as LinearFunctions, OptionPrim};
use ksl_value::root::RootSet;
use ksl_value::value::{Capture, Key, Receiver as ValueReceiver, TaskHandle, Value};

use super::effect::Effect;
use crate::runtime::gc::Marker;

/// 调用/原语的结果续延帧.
pub(super) struct LinearFrame {
    pub(super) function: Arc<LinearFunction>,
    pub(super) target: BlockId,
    /// 目标块除结果参数外的其余参数值.
    pub(super) live: Live,
    pub(super) captures: Arc<[Capture]>,
    pub(super) functions: Arc<LinearFunctions>,
}

/// 续延帧的其余参数值; 常见 0 到 1 个内联, 更多存堆.
pub(super) enum Live {
    Zero,
    One(Value),
    Many(Vec<Value>),
}

impl Live {
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Zero => 0,
            Self::One(_) => 1,
            Self::Many(values) => values.len(),
        }
    }

    /// 遍历持有的值; 环回收根标记用.
    pub(super) fn for_each(&self, visit: &mut impl FnMut(&Value)) {
        match self {
            Self::Zero => {},
            Self::One(value) => visit(value),
            Self::Many(values) => {
                for value in values {
                    visit(value);
                }
            },
        }
    }
}

/// 执行状态: 块, 指令下标, 槽位与捕获; 当前函数由控制状态持有.
pub(super) struct LinearState {
    pub(super) block: BlockId,
    pub(super) instr: usize,
    /// 槽位值; 线性化保证读取前已绑定.
    pub(super) locals: Vec<Value>,
    /// 槽位绑定标记; 仅调试构建维护, 用于检测线性化缺陷.
    #[cfg(debug_assertions)]
    pub(super) defined: Vec<bool>,
    pub(super) captures: Arc<[Capture]>,
    pub(super) functions: Arc<LinearFunctions>,
}

/// 一次调度片段的结局.
pub(crate) enum RunOutcome {
    Finished(Value),
    Suspended(Wait),
    /// 交回一个需要协调器执行的效果; 执行结果经 `resume` 交回.
    Effect(Effect),
    /// 预算耗尽, 保留执行状态后重新排队.
    Yield,
}

/// 并发原语的挂起原因.
pub(crate) enum Wait {
    Join {
        target: Arc<TaskHandle>,
        span: Span,
    },
    ReceiveChannel {
        receiver: ValueReceiver,
        timeout: Option<u64>,
        span: Span,
    },
    Sleep {
        millis: u64,
        span: Span,
    },
    /// 网络操作的目标句柄; 在操作完成前作为环回收根.
    Io {
        op_id: u64,
        /// 目标句柄由 `Wait::Io` 持有; 不登记就会在标记中不可见.
        roots: RootSet,
    },
}

/// 稳定归并排序的迭代状态.
///
/// 每一轮归并把相邻长度为 `width` 的段合并到 `buffer`, 完成后交换缓冲.
/// 比较通过用户函数完成, 因此每遇到一次比较就挂起并保存此帧.
pub(super) struct SortLoop {
    pub(super) items: Vec<Value>,
    pub(super) buffer: Vec<Value>,
    pub(super) function: Value,
    pub(super) elem: Type,
    pub(super) width: usize,
    pub(super) left_start: usize,
    pub(super) left_end: usize,
    pub(super) right_start: usize,
    pub(super) right_end: usize,
    pub(super) i: usize,
    pub(super) j: usize,
    pub(super) k: usize,
    pub(super) span: Span,
}

/// 高阶列表操作的迭代状态.
pub(super) struct ListLoop {
    pub(super) op: ListOpKind,
    pub(super) function: Value,
    pub(super) list: ksl_value::value::List,
    /// 第一个输入列表的当前下标.
    pub(super) pos: usize,
    /// `ZipWith` 的第二个输入列表; 其余操作为 None.
    pub(super) second: Option<ksl_value::value::List>,
    /// `ZipWith` 第二个输入列表的当前下标.
    pub(super) pos2: usize,
    pub(super) current: Option<Value>,
    /// `ZipWith` 的第二个当前元素.
    pub(super) current2: Option<Value>,
    /// 带下标操作的当前下标.
    pub(super) index: u64,
    pub(super) kept: ksl_value::value::List,
    pub(super) acc: Value,
    pub(super) span: Span,
}

pub(super) struct DictFilterLoop {
    pub(super) entries: Vec<(Key, Value)>,
    pub(super) index: usize,
    pub(super) predicate: Value,
    pub(super) kept: imbl::OrdMap<Key, Value>,
    pub(super) span: Span,
}

pub(super) struct SetFilterLoop {
    pub(super) items: Vec<Key>,
    pub(super) index: usize,
    pub(super) predicate: Value,
    pub(super) kept: imbl::OrdSet<Key>,
    pub(super) span: Span,
}

pub(super) enum Kont {
    /// 调用/原语的结果续延; 帧本身在 `Machine::linear_frames` 栈顶.
    Linear,
    ListLoop(Box<ListLoop>),
    Sort(Box<SortLoop>),
    DictFilter(Box<DictFilterLoop>),
    SetFilter(Box<SetFilterLoop>),
    OptionMap {
        op: OptionPrim,
    },
}

/// 高阶列表循环的下一步.
pub(super) enum ListResume {
    /// 直接进入闭包函数.
    Call(Arc<LinearFunction>, LinearState),
    /// 循环得到最终值.
    Done(Value),
    /// 已设置控制状态, 交回调度循环.
    Control,
}

pub(super) enum Control {
    /// 推进一个线性函数: 当前函数与帧状态.
    Run(Arc<LinearFunction>, LinearState),
    Return(Value),
    Suspend(Wait),
    /// 重新检查 Channel; 消息可能已被其他消费者取走.
    RetryReceiveChannel {
        receiver: ValueReceiver,
        timeout: Option<u64>,
        span: Span,
    },
    Effect(Effect),
    Fail(Error),
    Halt,
}

impl Control {
    pub(super) fn trace(&self, marker: &mut Marker) {
        match self {
            Self::Run(_, state) => {
                for value in &state.locals {
                    marker.mark_value(value);
                }
                marker.mark_captures(&state.captures);
            },
            Self::Return(value) => marker.mark_value(value),
            Self::Suspend(wait) => wait.trace(marker),
            Self::Effect(effect) => effect.trace(marker),
            Self::RetryReceiveChannel { receiver, .. } => {
                marker.mark_channel(receiver.handle());
            },
            Self::Fail(_) | Self::Halt => {},
        }
    }
}

impl Wait {
    pub(crate) fn trace(&self, marker: &mut Marker) {
        match self {
            Self::Join { target, .. } => marker.mark_task(target),
            Self::ReceiveChannel { receiver, .. } => marker.mark_channel(receiver.handle()),
            Self::Io { roots, .. } => marker.mark_roots(roots),
            Self::Sleep { .. } => {},
        }
    }
}

impl Kont {
    pub(super) fn trace(&self, marker: &mut Marker) {
        match self {
            Self::DictFilter(frame) => {
                marker.mark_value(&frame.predicate);
                for (_, value) in &frame.entries {
                    marker.mark_value(value);
                }
                for value in frame.kept.values() {
                    marker.mark_value(value);
                }
            },
            Self::SetFilter(frame) => marker.mark_value(&frame.predicate),
            Self::ListLoop(frame) => {
                marker.mark_value(&frame.function);
                if let ksl_value::value::List::Values(items) = &frame.list {
                    for item in items {
                        marker.mark_value(item);
                    }
                }
                if let Some(second) = &frame.second
                    && let ksl_value::value::List::Values(items) = second
                {
                    for item in items {
                        marker.mark_value(item);
                    }
                }
                if let Some(current) = &frame.current {
                    marker.mark_value(current);
                }
                if let Some(current) = &frame.current2 {
                    marker.mark_value(current);
                }
                if let ksl_value::value::List::Values(items) = &frame.kept {
                    for item in items {
                        marker.mark_value(item);
                    }
                }
                marker.mark_value(&frame.acc);
            },
            Self::Sort(frame) => {
                marker.mark_value(&frame.function);
                for item in &frame.items {
                    marker.mark_value(item);
                }
                for item in &frame.buffer {
                    marker.mark_value(item);
                }
            },
            // 线性帧的值由 `Machine::linear_frames` 统一追踪.
            Self::Linear | Self::OptionMap { .. } => {},
        }
    }
}
