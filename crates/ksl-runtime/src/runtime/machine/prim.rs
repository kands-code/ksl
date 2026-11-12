//! 同步原语的实参游标与通用分派.
//!
//! 实参从调用方缓冲按游标取走, 位置换成 `Nil`; 需要挂起或回调用户函数的原语
//! 直接推进控制状态, 其余同步原语在 `run_sync_prim` 中分派.

use std::sync::Arc;

use ksl_base::name::{Name, keywords};
use ksl_base::source::Span;
use ksl_base::types::Type;
use ksl_catalog::ops::{DictOpKind, ListOpKind, SetOpKind};
use ksl_diagnostics::error::{ErrorKind, RuntimeError as Error};
use ksl_plan::PrimOp;
use ksl_value::value::{
    ChannelHandle, ChannelWake, Receiver as ValueReceiver, Sender as ValueSender, TaskHandle,
    Value, data_value0, option_none, option_some, result_err, result_ok,
};

use super::{Control, Effect, Machine, Wait};
use crate::runtime::event::Event;

/// 原语实参游标: 统一参数形态检查与错误报告.
///
/// 值从调用方的实参缓冲按游标取走, 位置换成 `Nil`; 缓冲由调用方回收.
pub(super) struct PrimArgs<'a> {
    args: &'a mut Vec<Value>,
    cursor: usize,
    pub(super) span: Span,
}

impl<'a> PrimArgs<'a> {
    pub(super) fn new(args: &'a mut Vec<Value>, span: Span) -> Self {
        Self {
            args,
            cursor: 0,
            span,
        }
    }

    pub(super) fn next(&mut self) -> Result<Value, Error> {
        let value = self
            .args
            .get_mut(self.cursor)
            .ok_or_else(|| Error::internal("内置操作参数不足"))?;
        self.cursor += 1;
        Ok(std::mem::replace(value, Value::Nil))
    }

    pub(super) fn list(&mut self) -> Result<Arc<ksl_value::value::List>, Error> {
        match self.next()? {
            Value::List(list) => Ok(list),
            _ => Err(Error::internal("List 操作的实参不是 List")),
        }
    }

    pub(super) fn count(&mut self) -> Result<usize, Error> {
        let value = self.next()?;
        count_from_value(&value, self.span)
    }

    pub(super) fn task(&mut self, what: &str) -> Result<Arc<TaskHandle>, Error> {
        match self.next()? {
            Value::Task(task) => Ok(task),
            _ => Err(Error::internal(format!("{what} 的目标不是 Task"))),
        }
    }

    pub(super) fn remaining(self) -> Vec<Value> {
        self.args.drain(self.cursor..).collect()
    }
}

/// 把计数实参转换为下标; 超出平台下标范围时报错.
pub(super) fn count_from_value(value: &Value, span: Span) -> Result<usize, Error> {
    match value {
        Value::U64(value) => usize::try_from(*value)
            .map_err(|_| Error::runtime(ErrorKind::CountOutOfRange, Some(span))),
        _ => Err(Error::internal("计数的实参不是 u64")),
    }
}

impl Machine {
    pub(super) fn run_prim(
        &mut self,
        op: PrimOp,
        mut args: Vec<Value>,
        ty: &Type,
        span: Span,
    ) -> Result<(), Error> {
        // 需要协调器执行或会挂起的原语自行推进控制状态; 其余同步原语统一走 `run_sync_prim`.
        let value = match op {
            PrimOp::List(ListOpKind::Sort) => return self.start_sort_loop(args, ty, span),
            PrimOp::List(op) if op.is_higher_order() => {
                return self.start_list_loop(op, args, ty, span);
            },
            PrimOp::Dict(DictOpKind::Filter) => return self.start_dict_filter(&args, span),
            PrimOp::Set(SetOpKind::Filter) => return self.start_set_filter(&args, span),
            PrimOp::Option(op) => return self.start_option_map(op, args, span),
            PrimOp::SpawnTask => {
                let mut args = PrimArgs::new(&mut args, span);
                let function = args.next()?;
                self.control = Control::Effect(Effect::SpawnTask {
                    function,
                    args: args.remaining(),
                });
                return Ok(());
            },
            PrimOp::Cancel => {
                let mut args = PrimArgs::new(&mut args, span);
                let target = args.task("Cancel")?;
                self.control = Control::Effect(Effect::Cancel { target });
                return Ok(());
            },
            PrimOp::Join => {
                let mut args = PrimArgs::new(&mut args, span);
                let target = args.task("Join")?;
                self.control = Control::Suspend(Wait::Join { target, span });
                return Ok(());
            },
            PrimOp::ReceiveChannel => {
                let mut args = PrimArgs::new(&mut args, span);
                let receiver = args.next()?;
                let timeout = args.next()?;
                let Value::Receiver(receiver) = receiver else {
                    return Err(Error::internal("@Receive 的目标不是 Receiver"));
                };
                let timeout = Self::parse_timeout(&timeout)?;
                self.receive_channel(receiver, timeout, span);
                return Ok(());
            },
            PrimOp::SetTimerChannel => return self.start_set_timer_channel(args, span),
            PrimOp::CancelTimer => return self.start_cancel_timer(args, span),
            PrimOp::Sleep => {
                let mut args = PrimArgs::new(&mut args, span);
                let Value::U64(millis) = args.next()? else {
                    return Err(Error::internal("Sleep 的时长不是 u64"));
                };
                if millis == 0 {
                    Value::Nil
                } else {
                    self.control = Control::Suspend(Wait::Sleep { millis, span });
                    return Ok(());
                }
            },
            PrimOp::EnterRawMode => {
                let task = ksl_io::io::enter_raw_mode_stdio_task(&args, Some(span))?;
                self.control = Control::Effect(Effect::SubmitIo { task });
                return Ok(());
            },
            PrimOp::ExitRawMode => {
                let task = ksl_io::io::exit_raw_mode_stdio_task(&args, Some(span))?;
                self.control = Control::Effect(Effect::SubmitIo { task });
                return Ok(());
            },
            _ => self.run_sync_prim(op, &mut args, ty, span)?,
        };
        self.control = Control::Return(value);
        Ok(())
    }

    /// 执行同步原语并直接返回结果.
    ///
    /// 只接受 `PrimOp::is_synchronous()` 为真的原语; 其余原语在 [`Self::run_prim`] 处理.
    pub(super) fn run_sync_prim(
        &mut self,
        op: PrimOp,
        args: &mut Vec<Value>,
        ty: &Type,
        span: Span,
    ) -> Result<Value, Error> {
        match op {
            PrimOp::List(op) => Self::list_prim(op, args, ty, span),
            PrimOp::Pair(op) => Self::pair_prim(op, args, span),
            PrimOp::DataGet { index } => {
                let mut args = PrimArgs::new(args, span);
                let Value::Data(data) = args.next()? else {
                    return Err(Error::internal("@DataGet 的实参不是 Data"));
                };
                let Some(value) = data.fields.get(usize::from(index)).cloned() else {
                    return Err(Error::internal("@DataGet 的字段下标越界"));
                };
                Ok(value)
            },
            PrimOp::Dict(op) => Self::dict_prim(op, args, ty),
            PrimOp::Set(op) => Self::set_prim(op, args, ty),
            PrimOp::DictLiteral => Self::dict_literal(args),
            PrimOp::SetLiteral => Self::set_literal(args),
            PrimOp::Option(op) => Self::option_prim(&op, args, span),
            PrimOp::OpenWindow => ksl_graphics::open_window(
                self.graphics.as_deref(),
                self.task_id,
                args,
                Some(span),
            ),
            PrimOp::CloseWindow => {
                ksl_graphics::close_window(self.graphics.as_deref(), self.task_id, Some(span))
            },
            PrimOp::Detach => {
                if !self.execution {
                    return Err(Error::runtime(ErrorKind::DetachInModuleInit, Some(span)));
                }
                let mut args = PrimArgs::new(args, span);
                let target = args.task("Detach")?;
                target.detach();
                Ok(Value::Nil)
            },
            PrimOp::Channel => {
                let wake = self.events.clone().map(|events| {
                    let wake: ChannelWake =
                        Arc::new(move |channel: &Arc<ChannelHandle>, target: u64| {
                            let _ = events.send(Event::ChannelWake {
                                target,
                                channel: Arc::clone(channel),
                            });
                        });
                    wake
                });
                let channel = Arc::new(ChannelHandle::new(wake));
                Ok(Value::Pair(Arc::new((
                    Value::Sender(ValueSender::new(Arc::clone(&channel))),
                    Value::Receiver(ValueReceiver::new(channel)),
                ))))
            },
            PrimOp::CloseChannel => {
                let mut args = PrimArgs::new(args, span);
                let target = args.next()?;
                match target {
                    Value::Sender(sender) => sender.handle().close_sender(),
                    Value::Receiver(receiver) => receiver.handle().close_receiver(),
                    _ => return Err(Error::internal("@Close 的目标不是 Channel 端点")),
                }
                Ok(Value::Nil)
            },
            PrimOp::SendChannel => self.send_channel(args, span),
            _ => Err(Error::internal("异步原语进入同步通道")),
        }
    }

    fn send_channel(&mut self, args: &mut Vec<Value>, span: Span) -> Result<Value, Error> {
        let mut args = PrimArgs::new(args, span);
        let sender = args.next()?;
        let message = args.next()?;
        let Value::Sender(sender) = sender else {
            return Err(Error::internal("@Send 的目标不是 Sender"));
        };
        match sender.send(message) {
            Ok(waiter) => {
                if let Some(target) = waiter {
                    self.notify(Event::ChannelWake {
                        target,
                        channel: Arc::clone(sender.handle()),
                    });
                }
                Ok(result_ok(Value::Nil))
            },
            Err(_closed) => Ok(result_err(channel_closed_value())),
        }
    }

    pub(super) fn receive_channel(
        &mut self,
        receiver: ValueReceiver,
        timeout: Option<u64>,
        span: Span,
    ) {
        match receiver.try_recv() {
            Ok(Some(value)) => {
                self.control = Control::Return(result_ok(option_some(value)));
            },
            Ok(None) if timeout == Some(0) => {
                self.control = Control::Return(result_ok(option_none()));
            },
            Ok(None) => {
                self.control = Control::Suspend(Wait::ReceiveChannel {
                    receiver,
                    timeout,
                    span,
                });
            },
            Err(_closed) => {
                self.control = Control::Return(result_err(channel_closed_value()));
            },
        }
    }
}

/// 构造 `ChannelError/Closed`.
fn channel_closed_value() -> Value {
    data_value0(keywords().channel_error_.clone(), Name::new("Closed"))
}
