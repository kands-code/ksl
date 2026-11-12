//! 高阶列表循环的迭代推进.

use std::sync::Arc;

use ksl_base::source::Span;
use ksl_base::types::Type;
use ksl_catalog::ops::ListOpKind;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::{List, Value, list_owned, option_none, option_some};

use super::super::{Control, Kont, LinearState, ListLoop, ListResume, Machine, PrimArgs};

impl Machine {
    pub(in crate::runtime::machine) fn start_list_loop(
        &mut self,
        op: ListOpKind,
        mut args: Vec<Value>,
        ty: &Type,
        span: Span,
    ) -> Result<(), Error> {
        let mut args = PrimArgs::new(&mut args, span);
        let (list, second, function, acc) = if op == ListOpKind::ZipWith {
            let first = list_owned(args.list()?);
            let second = list_owned(args.list()?);
            let function = args.next()?;
            (first, Some(second), function, Value::Nil)
        } else {
            let list = list_owned(args.list()?);
            let function = args.next()?;
            let acc = if matches!(op, ListOpKind::Fold | ListOpKind::PrefixFold) {
                args.next()?
            } else {
                Value::Nil
            };
            (list, None, function, acc)
        };
        let mut kept = match op {
            ListOpKind::Map
            | ListOpKind::MapIndexed
            | ListOpKind::PrefixFold
            | ListOpKind::ZipWith => List::empty_for(ty),
            ListOpKind::Filter | ListOpKind::TakeWhile | ListOpKind::DropWhile => {
                list.same_shape()
            },
            _ => List::empty_values(),
        };
        if op == ListOpKind::PrefixFold {
            kept.push_back(acc.clone());
        }
        self.advance_list_loop(Box::new(ListLoop {
            op,
            function,
            list,
            pos: 0,
            second,
            pos2: 0,
            current: None,
            current2: None,
            index: 0,
            kept,
            acc,
            span,
        }))
    }

    fn advance_list_loop(&mut self, frame: Box<ListLoop>) -> Result<(), Error> {
        match self.list_loop_call(frame)? {
            ListResume::Call(function, state) => {
                self.control = Control::Run(function, state);
                Ok(())
            },
            ListResume::Done(value) => {
                self.control = Control::Return(value);
                Ok(())
            },
            ListResume::Control => Ok(()),
        }
    }

    /// 取下一个元素并调用循环函数; 闭包直接进入, 其余交回控制层.
    fn list_loop_call(&mut self, mut frame: Box<ListLoop>) -> Result<ListResume, Error> {
        // 下标游标逐元素推进, 不做逐元素的 skip; 列表整体留在帧中供环回收追踪.
        let item = if frame.op == ListOpKind::ZipWith {
            let Some(first) = frame.list.get_value(frame.pos) else {
                return Ok(ListResume::Done(Self::list_loop_result(frame)?));
            };
            let Some(second) = frame
                .second
                .as_ref()
                .and_then(|list| list.get_value(frame.pos2))
            else {
                return Ok(ListResume::Done(Self::list_loop_result(frame)?));
            };
            frame.pos += 1;
            frame.pos2 += 1;
            frame.current2 = Some(second.clone());
            (first, Some(second))
        } else {
            let Some(item) = frame.list.get_value(frame.pos) else {
                return Ok(ListResume::Done(Self::list_loop_result(frame)?));
            };
            frame.pos += 1;
            (item, None)
        };
        let mut args = self.take_values();
        // 只有判定类操作需要保留原元素以决定是否放入结果.
        let keep_current = matches!(
            frame.op,
            ListOpKind::Filter
                | ListOpKind::FindIndex
                | ListOpKind::TakeWhile
                | ListOpKind::DropWhile
        );
        if keep_current {
            frame.current = Some(item.0.clone());
        }
        match frame.op {
            ListOpKind::Fold | ListOpKind::PrefixFold => {
                args.push(item.0);
                args.push(frame.acc.clone());
            },
            ListOpKind::MapIndexed => {
                let index = frame.index;
                frame.index += 1;
                args.push(Value::U64(index));
                args.push(item.0);
            },
            ListOpKind::FindIndex => {
                frame.index += 1;
                args.push(item.0);
            },
            ListOpKind::ZipWith => {
                args.push(item.0);
                args.push(item.1.expect("ZipWith 本轮应有第二元素"));
            },
            _ => args.push(item.0),
        }
        let function = frame.function.clone();
        let span = frame.span;
        if let Value::Closure(closure) = function {
            if args.len() != closure.arity {
                return Err(Error::internal("实参个数不符"));
            }
            // 新函数的槽位缓冲与循环帧分离, 实参可以直接写入.
            let callee = Arc::clone(&closure.function);
            let entry_block = callee.entry;
            let entry = &callee.blocks[entry_block.index() as usize];
            let slot_count = entry.slot_count;
            let mut locals = self.take_locals(slot_count);
            for (index, value) in args.iter_mut().enumerate() {
                locals[index] = std::mem::replace(value, Value::Nil);
            }
            self.recycle_values(args);
            #[cfg(debug_assertions)]
            let defined = {
                let mut defined = vec![false; slot_count];
                defined[..entry.param_count].fill(true);
                defined
            };
            self.kont.push(Kont::ListLoop(frame));
            let next = LinearState {
                block: entry_block,
                instr: 0,
                locals,
                #[cfg(debug_assertions)]
                defined,
                captures: closure.captures(),
                functions: Arc::clone(&closure.functions),
            };
            return Ok(ListResume::Call(callee, next));
        }
        self.kont.push(Kont::ListLoop(frame));
        self.apply_value(function, args, Some(span))?;
        Ok(ListResume::Control)
    }

    /// 把循环函数的返回值交回循环状态机; 提前结束时返回最终值.
    fn list_loop_accept(frame: &mut ListLoop, value: Value) -> Result<Option<Value>, Error> {
        let current = frame.current.take();
        match frame.op {
            ListOpKind::Map | ListOpKind::MapIndexed | ListOpKind::ZipWith => {
                frame.kept.push_back(value);
                Ok(None)
            },
            ListOpKind::Filter => {
                let Value::Bool(keep) = value else {
                    return Err(Error::internal("过滤函数未返回 bool"));
                };
                if keep {
                    frame.kept.push_back(
                        current.ok_or_else(|| Error::internal("过滤循环缺少当前元素"))?,
                    );
                }
                Ok(None)
            },
            ListOpKind::TakeWhile => {
                let Value::Bool(keep) = value else {
                    return Err(Error::internal("条件函数未返回 bool"));
                };
                if keep {
                    frame
                        .kept
                        .push_back(current.ok_or_else(|| Error::internal("循环缺少当前元素"))?);
                    Ok(None)
                } else {
                    let empty = frame.kept.same_shape();
                    Ok(Some(Value::List(Arc::new(std::mem::replace(
                        &mut frame.kept,
                        empty,
                    )))))
                }
            },
            ListOpKind::DropWhile => {
                let Value::Bool(drop) = value else {
                    return Err(Error::internal("条件函数未返回 bool"));
                };
                if drop {
                    Ok(None)
                } else {
                    let mut result = frame.list.skip(frame.pos);
                    result.push_front(
                        current.ok_or_else(|| Error::internal("循环缺少当前元素"))?,
                    );
                    Ok(Some(Value::List(Arc::new(result))))
                }
            },
            ListOpKind::Any | ListOpKind::All => {
                let Value::Bool(verdict) = value else {
                    return Err(Error::internal("判定函数未返回 bool"));
                };
                let expect = frame.op == ListOpKind::Any;
                if verdict == expect {
                    Ok(Some(Value::Bool(expect)))
                } else {
                    Ok(None)
                }
            },
            ListOpKind::FindIndex => {
                let Value::Bool(found) = value else {
                    return Err(Error::internal("查找函数未返回 bool"));
                };
                if found {
                    let index = frame
                        .index
                        .checked_sub(1)
                        .ok_or_else(|| Error::internal("查找循环缺少下标"))?;
                    Ok(Some(option_some(Value::U64(index))))
                } else {
                    Ok(None)
                }
            },
            ListOpKind::Fold => {
                frame.acc = value;
                Ok(None)
            },
            ListOpKind::PrefixFold => {
                frame.acc = value.clone();
                frame.kept.push_back(value);
                Ok(None)
            },
            _ => Err(Error::internal("非法的 List 循环操作")),
        }
    }

    /// 列表耗尽时的最终值.
    fn list_loop_result(frame: Box<ListLoop>) -> Result<Value, Error> {
        let frame = *frame;
        let value = match frame.op {
            ListOpKind::Map
            | ListOpKind::MapIndexed
            | ListOpKind::Filter
            | ListOpKind::TakeWhile
            | ListOpKind::DropWhile
            | ListOpKind::PrefixFold
            | ListOpKind::ZipWith => Value::List(Arc::new(frame.kept)),
            ListOpKind::Any => Value::Bool(false),
            ListOpKind::All => Value::Bool(true),
            ListOpKind::FindIndex => option_none(),
            ListOpKind::Fold => frame.acc,
            _ => return Err(Error::internal("非法的 List 循环操作")),
        };
        Ok(value)
    }

    /// 循环继续: 把返回值交给循环, 返回下一步.
    pub(in crate::runtime::machine) fn list_loop_resume(
        &mut self,
        mut frame: Box<ListLoop>,
        value: Value,
    ) -> Result<ListResume, Error> {
        if let Some(result) = Self::list_loop_accept(&mut frame, value)? {
            return Ok(ListResume::Done(result));
        }
        self.list_loop_call(frame)
    }

    pub(in crate::runtime::machine) fn list_loop_return(
        &mut self,
        frame: Box<ListLoop>,
        value: Value,
    ) -> Result<(), Error> {
        match self.list_loop_resume(frame, value)? {
            ListResume::Call(function, state) => {
                self.control = Control::Run(function, state);
                Ok(())
            },
            ListResume::Done(value) => {
                self.control = Control::Return(value);
                Ok(())
            },
            ListResume::Control => Ok(()),
        }
    }
}
