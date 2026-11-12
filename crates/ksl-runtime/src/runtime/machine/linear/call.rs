//! 线性执行器的调用, 返回与块切换.

use std::sync::Arc;

use ksl_base::source::Span;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_plan::{BlockId, Function as LinearFunction, Operand, Terminator, VarRef};
use ksl_value::value::Value;

use super::super::operand::{eval_into, eval_operand, eval_values};
use super::super::{Control, Kont, LinearFrame, LinearState, ListResume, Live, Machine};
use crate::runtime::gc::GcRegistry;

impl Machine {
    /// 尾调用: 闭包就地进入目标函数; 内置函数交回控制层.
    pub(super) fn start_tail_call(
        &mut self,
        callee: &Operand,
        args: &[Operand],
        state: &mut LinearState,
        gc: &GcRegistry,
        span: Span,
    ) -> Result<Option<(Arc<LinearFunction>, LinearState)>, Error> {
        let callee = eval_operand(callee, state, gc)?;
        let Value::Closure(closure) = callee else {
            let mut values = self.take_values();
            eval_into(args, state, gc, &mut values)?;
            self.recycle_locals(state);
            self.apply_value(callee, values, Some(span))?;
            return Ok(None);
        };
        if args.len() != closure.arity {
            return Err(Error::internal("实参个数不符"));
        }
        // 新函数的槽位缓冲与调用方分离, 参数可以直接写入, 不需要中间缓冲.
        let function = Arc::clone(&closure.function);
        let entry = &function.blocks[function.entry.index() as usize];
        let mut locals = self.take_locals(entry.slot_count);
        for (index, arg) in args.iter().enumerate() {
            locals[index] = eval_operand(arg, state, gc)?;
        }
        #[cfg(debug_assertions)]
        let defined = {
            let mut defined = vec![false; entry.slot_count];
            defined[..entry.param_count].fill(true);
            defined
        };
        self.recycle_locals(state);
        let next = LinearState {
            block: function.entry,
            instr: 0,
            locals,
            #[cfg(debug_assertions)]
            defined,
            captures: closure.captures(),
            functions: Arc::clone(&closure.functions),
        };
        Ok(Some((function, next)))
    }

    /// 返回: 线性续延就地进入目标块; 其余续延交回控制层.
    pub(super) fn start_return(
        &mut self,
        value: &Operand,
        state: &mut LinearState,
        budget: &mut usize,
        gc: &GcRegistry,
    ) -> Result<Option<(Arc<LinearFunction>, LinearState)>, Error> {
        let mut value = eval_operand(value, state, gc)?;
        self.recycle_locals(state);
        loop {
            let Some(frame) = self.kont.pop() else {
                self.control = Control::Return(value);
                return Ok(None);
            };
            match frame {
                Kont::Linear => {
                    // 与经控制态的返回一致, 返回续延帧计一步.
                    *budget = budget.saturating_sub(1);
                    let frame = self.linear_frames.pop().expect("续延帧栈不一致");
                    let LinearFrame {
                        function,
                        target,
                        live,
                        captures,
                        functions,
                    } = frame;
                    let next = self.enter_block_with_result(
                        &function,
                        target,
                        value,
                        live,
                        captures,
                        functions,
                    );
                    return Ok(Some((function, next)));
                },
                Kont::ListLoop(frame) => match self.list_loop_resume(frame, value)? {
                    ListResume::Call(function, next) => {
                        return Ok(Some((function, next)));
                    },
                    ListResume::Done(result) => value = result,
                    ListResume::Control => return Ok(None),
                },
                Kont::Sort(frame) => match self.sort_resume(frame, &value)? {
                    ListResume::Call(function, next) => {
                        return Ok(Some((function, next)));
                    },
                    ListResume::Done(result) => value = result,
                    ListResume::Control => return Ok(None),
                },
                other => {
                    self.kont.push(other);
                    self.control = Control::Return(value);
                    return Ok(None);
                },
            }
        }
    }

    /// 同函数基本块切换: 参数求值完毕后原地重置槽位与指令下标.
    #[inline]
    pub(super) fn switch_block(
        function: &Arc<LinearFunction>,
        state: &mut LinearState,
        target: BlockId,
        args: &mut Vec<Value>,
    ) {
        let block = &function.blocks[target.index() as usize];
        debug_assert_eq!(args.len(), block.param_count, "基本块参数个数不符");
        // 非参数槽位在块内先写后读, 旧值最迟到该次写入时释放, 无需全量清空.
        let slots = block.slot_count;
        if state.locals.len() < slots {
            state.locals.resize(slots, Value::Nil);
        } else {
            state.locals.truncate(slots);
        }
        #[cfg(debug_assertions)]
        {
            state.defined.clear();
            state.defined.resize(slots, false);
        }
        for (slot, value) in args.drain(..).enumerate() {
            state.locals[slot] = value;
            #[cfg(debug_assertions)]
            {
                state.defined[slot] = true;
            }
        }
        state.block = target;
        state.instr = 0;
    }

    // 终止指令分派; 指令批, 同函数块切换, 尾调用与返回已在 `run_linear` 内联处理.
    // 状态在终止指令后不再使用, 按值传入并回收.
    pub(super) fn step_term(
        &mut self,
        term: &Terminator,
        function: &Arc<LinearFunction>,
        mut state: LinearState,
        gc: &GcRegistry,
    ) -> Result<(), Error> {
        match term {
            Terminator::Call {
                callee,
                args,
                target,
                live,
                span,
            } => {
                let callee = eval_operand(callee, &state, gc)?;
                let live_values = self.take_live(live, &state, gc)?;
                if let Value::Closure(closure) = callee {
                    if args.len() != closure.arity {
                        return Err(Error::internal("实参个数不符"));
                    }
                    // 新函数的槽位缓冲与调用方分离, 参数可以直接写入.
                    let callee_function = Arc::clone(&closure.function);
                    let entry_block = callee_function.entry;
                    let entry = &callee_function.blocks[entry_block.index() as usize];
                    let slot_count = entry.slot_count;
                    let mut locals = self.take_locals(slot_count);
                    for (index, arg) in args.iter().enumerate() {
                        locals[index] = eval_operand(arg, &state, gc)?;
                    }
                    #[cfg(debug_assertions)]
                    let defined = {
                        let mut defined = vec![false; slot_count];
                        defined[..entry.param_count].fill(true);
                        defined
                    };
                    self.push_linear_frame(function, state, *target, live_values);
                    self.control = Control::Run(
                        callee_function,
                        LinearState {
                            block: entry_block,
                            instr: 0,
                            locals,
                            #[cfg(debug_assertions)]
                            defined,
                            captures: closure.captures(),
                            functions: Arc::clone(&closure.functions),
                        },
                    );
                } else {
                    let mut call_args = self.take_values();
                    eval_into(args, &state, gc, &mut call_args)?;
                    self.push_linear_frame(function, state, *target, live_values);
                    self.apply_value(callee, call_args, Some(*span))?;
                }
            },
            Terminator::Prim {
                op,
                args,
                ty,
                target,
                live,
                span,
                ..
            } => {
                let args = eval_values(args, &state, gc)?;
                let live_values = self.take_live(live, &state, gc)?;
                self.push_linear_frame(function, state, *target, live_values);
                self.run_prim(op.clone(), args, ty, *span)?;
            },
            Terminator::Exit { value } => {
                let value = eval_operand(value, &state, gc)?;
                self.recycle_locals(&mut state);
                let Value::U8(code) = value else {
                    return Err(Error::internal("退出码不是 u8"));
                };
                return Err(Error::Exit(code));
            },
            Terminator::Halt => {
                return Err(Error::internal("释放占位节点进入执行"));
            },
            Terminator::Fail {
                kind,
                message,
                span,
            } => {
                let message = eval_operand(message, &state, gc)?;
                self.recycle_locals(&mut state);
                let Value::Str(text) = message else {
                    return Err(Error::internal("失败信息不是 string"));
                };
                let kind =
                    ksl_diagnostics::error::ErrorKind::from_fail(*kind, text.to_string());
                return Err(Error::runtime(kind, Some(*span)));
            },
            Terminator::Jump { .. }
            | Terminator::If { .. }
            | Terminator::Match { .. }
            | Terminator::TailCall { .. }
            | Terminator::Return { .. } => {
                unreachable!("块内切换, 尾调用与返回已在 run_linear 内联处理");
            },
        }
        Ok(())
    }

    /// 压入续延帧; 状态随终止指令结束, 捕获按值移入帧.
    fn push_linear_frame(
        &mut self,
        function: &Arc<LinearFunction>,
        mut state: LinearState,
        target: BlockId,
        live: Live,
    ) {
        self.recycle_locals(&mut state);
        let LinearState {
            captures,
            functions,
            ..
        } = state;
        self.linear_frames.push(LinearFrame {
            target,
            live,
            function: Arc::clone(function),
            captures,
            functions,
        });
        self.kont.push(Kont::Linear);
    }
}

/// 目标块参数能否直接写入槽位.
///
/// 按目标下标递增写入第 `index` 个槽位; 只要每个参数读取的槽位不在其目标位置之前,
/// 写入就不会破坏后续参数仍在读的值. 读取槽位可以是不属于参数的临时槽位.
pub(super) fn args_are_direct(args: &[Operand]) -> bool {
    args.iter().enumerate().all(|(index, arg)| match arg {
        Operand::Var(VarRef::Local(slot)) => *slot as usize >= index,
        _ => true,
    })
}

/// 把目标块参数直接求值并写入槽位; 参数与目标槽位相同时跳过.
pub(super) fn switch_block_direct(
    function: &Arc<LinearFunction>,
    state: &mut LinearState,
    target: BlockId,
    args: &[Operand],
    gc: &GcRegistry,
) -> Result<(), Error> {
    let block = &function.blocks[target.index() as usize];
    debug_assert_eq!(args.len(), block.param_count, "基本块参数个数不符");
    for (index, arg) in args.iter().enumerate() {
        if let Operand::Var(VarRef::Local(slot)) = arg
            && *slot as usize == index
        {
            continue;
        }
        let value = eval_operand(arg, state, gc)?;
        if index >= state.locals.len() {
            state.locals.resize(index + 1, Value::Nil);
        }
        state.locals[index] = value;
    }
    let slots = block.slot_count;
    if state.locals.len() < slots {
        state.locals.resize(slots, Value::Nil);
    } else {
        state.locals.truncate(slots);
    }
    #[cfg(debug_assertions)]
    {
        state.defined.clear();
        state.defined.resize(slots, false);
        state.defined[..args.len()].fill(true);
    }
    state.block = target;
    state.instr = 0;
    Ok(())
}
