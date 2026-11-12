//! 线性 IR 解释: 槽位, 捕获与基本块.
//!
//! 线性代码已完成闭包转换: 捕获下标取捕获值, 递归定义共享写一次单元,
//! 变量读取按槽位或捕获下标取值, 不查名字环境.
//! 续延是目标基本块, 跳转时显式传入参数值.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use ksl_diagnostics::error::RuntimeError as Error;
use ksl_plan::{
    BlockId, Function as LinearFunction, Functions as LinearFunctions, GlobalTarget, Instr,
    Operand, RecBinding, Terminator,
};
use ksl_value::value::{Capture, FixCell, Value};

use super::eval::closure_linear;
use super::operand::{
    clear_local, eval_captures, eval_into, eval_operand, match_linear, set_local,
};
use super::{Control, LinearState, Live, Machine};
use crate::runtime::gc::GcRegistry;

mod call;
mod prim;

use call::{args_are_direct, switch_block_direct};

/// 槽位缓冲池的上限; 超出上限的缓冲直接释放.
const LOCALS_POOL_CAP: usize = 16;
/// 参数求值缓冲池的上限与可复用容量.
const VALUE_BUFFER_POOL_CAP: usize = 16;
const VALUE_BUFFER_CAPACITY: usize = 64;

impl Machine {
    /// 进入基本块: 参数占据前若干连续槽位; 槽位缓冲优先从池中复用.
    pub(super) fn enter_block(
        &mut self,
        function: &Arc<LinearFunction>,
        block: BlockId,
        args: &mut Vec<Value>,
        captures: Arc<[Capture]>,
        functions: Arc<LinearFunctions>,
    ) -> LinearState {
        let target = &function.blocks[block.index() as usize];
        debug_assert_eq!(args.len(), target.param_count, "基本块参数个数不符");
        let mut locals = self.take_locals(target.slot_count);
        for (slot, value) in args.drain(..).enumerate() {
            locals[slot] = value;
        }
        #[cfg(debug_assertions)]
        let defined = {
            let mut defined = vec![false; target.slot_count];
            defined[..target.param_count].fill(true);
            defined
        };
        LinearState {
            block,
            instr: 0,
            locals,
            #[cfg(debug_assertions)]
            defined,
            captures,
            functions,
        }
    }

    /// 进入续延目标块: 结果占据第一个参数槽, 其余活跃值随后.
    pub(super) fn enter_block_with_result(
        &mut self,
        function: &Arc<LinearFunction>,
        block: BlockId,
        result: Value,
        live: Live,
        captures: Arc<[Capture]>,
        functions: Arc<LinearFunctions>,
    ) -> LinearState {
        let target = &function.blocks[block.index() as usize];
        debug_assert_eq!(live.len() + 1, target.param_count, "续延参数个数不符");
        let mut locals = self.take_locals(target.slot_count);
        locals[0] = result;
        match live {
            Live::Zero => {},
            Live::One(value) => locals[1] = value,
            Live::Many(mut values) => {
                for (slot, value) in values.iter_mut().enumerate() {
                    locals[slot + 1] = std::mem::replace(value, Value::Nil);
                }
                self.recycle_values(values);
            },
        }
        #[cfg(debug_assertions)]
        let defined = {
            let mut defined = vec![false; target.slot_count];
            defined[..target.param_count].fill(true);
            defined
        };
        LinearState {
            block,
            instr: 0,
            locals,
            #[cfg(debug_assertions)]
            defined,
            captures,
            functions,
        }
    }

    pub(super) fn take_locals(&mut self, slots: usize) -> Vec<Value> {
        if let Some(mut locals) = self.locals_pool.pop() {
            locals.resize(slots, Value::Nil);
            locals
        } else {
            vec![Value::Nil; slots]
        }
    }

    /// 回收状态持有的槽位缓冲; 入池前已清空, 池中缓冲不含存活值.
    fn recycle_locals(&mut self, state: &mut LinearState) {
        let mut locals = std::mem::take(&mut state.locals);
        locals.clear();
        if self.locals_pool.len() < LOCALS_POOL_CAP {
            self.locals_pool.push(locals);
        }
    }

    /// 取一个空的参数求值缓冲; 池为空时新建.
    #[inline]
    pub(super) fn take_values(&mut self) -> Vec<Value> {
        self.value_buffers.pop().unwrap_or_default()
    }

    /// 求值一组操作数并返回缓冲; 调用方用完后回收.
    fn take_live(
        &mut self,
        operands: &[Operand],
        state: &LinearState,
        gc: &GcRegistry,
    ) -> Result<Live, Error> {
        match operands {
            [] => Ok(Live::Zero),
            [operand] => Ok(Live::One(eval_operand(operand, state, gc)?)),
            _ => {
                let mut values = self.take_values();
                eval_into(operands, state, gc, &mut values)?;
                Ok(Live::Many(values))
            },
        }
    }

    /// 回收参数求值缓冲; 超出池上限或容量过大的缓冲直接释放.
    #[inline]
    pub(super) fn recycle_values(&mut self, mut values: Vec<Value>) {
        values.clear();
        if self.value_buffers.len() < VALUE_BUFFER_POOL_CAP
            && values.capacity() <= VALUE_BUFFER_CAPACITY
        {
            self.value_buffers.push(values);
        }
    }

    pub(super) fn run_linear(
        &mut self,
        mut function: Arc<LinearFunction>,
        mut state: LinearState,
        gc: &GcRegistry,
        budget: &mut usize,
    ) -> Result<bool, Error> {
        // 当前函数随控制状态持有, 推进期间只借用.
        // 预算耗尽时停在当前指令之前, 把控制状态原样留给下一次调度.
        // 不要求以基本块为让出单位.
        loop {
            if *budget == 0 {
                self.control = Control::Run(function, state);
                return Ok(true);
            }
            let block = &function.blocks[state.block.index() as usize];
            self.run_instrs(&mut state, &block.instrs, budget, gc)?;
            if *budget == 0 {
                continue;
            }
            *budget -= 1;
            // 同函数块切换原地复用槽位缓冲, 不经控制状态往返.
            match &block.term {
                Terminator::Jump { target, args } => {
                    if args_are_direct(args) {
                        switch_block_direct(&function, &mut state, *target, args, gc)?;
                    } else {
                        let mut values = self.take_values();
                        eval_into(args, &state, gc, &mut values)?;
                        Self::switch_block(&function, &mut state, *target, &mut values);
                        self.recycle_values(values);
                    }
                },
                Terminator::If { cond, then, els } => {
                    let cond = eval_operand(cond, &state, gc)?;
                    let Value::Bool(cond) = cond else {
                        return Err(Error::internal("条件不是 bool"));
                    };
                    let target = if cond { then } else { els };
                    if args_are_direct(&target.args) {
                        switch_block_direct(
                            &function,
                            &mut state,
                            target.block,
                            &target.args,
                            gc,
                        )?;
                    } else {
                        let mut values = self.take_values();
                        eval_into(&target.args, &state, gc, &mut values)?;
                        Self::switch_block(&function, &mut state, target.block, &mut values);
                        self.recycle_values(values);
                    }
                },
                Terminator::Match { value, arms } => {
                    let value = eval_operand(value, &state, gc)?;
                    let mut values = self.take_values();
                    let mut found = None;
                    for arm in arms {
                        if match_linear(&arm.pattern, &value, &mut values) {
                            found = Some(arm);
                            break;
                        }
                    }
                    let Some(arm) = found else {
                        return Err(Error::internal("模式匹配没有命中分支"));
                    };
                    eval_into(&arm.live, &state, gc, &mut values)?;
                    Self::switch_block(&function, &mut state, arm.target, &mut values);
                    self.recycle_values(values);
                },
                // 尾调用与返回在抽象机内就地完成, 不经控制状态.
                Terminator::TailCall { callee, args, span } => {
                    if let Some((next_function, next_state)) =
                        self.start_tail_call(callee, args, &mut state, gc, *span)?
                    {
                        function = next_function;
                        state = next_state;
                        continue;
                    }
                    return Ok(false);
                },
                Terminator::Return { value } => {
                    if let Some((next_function, next_state)) =
                        self.start_return(value, &mut state, budget, gc)?
                    {
                        function = next_function;
                        state = next_state;
                        continue;
                    }
                    return Ok(false);
                },
                // 被调与续延走常规路径; 同步内置与同步原语已在降级期成为块内指令.
                _ => {
                    self.step_term(&block.term, &function, state, gc)?;
                    return Ok(false);
                },
            }
        }
    }

    /// 在预算内连续执行当前基本块的指令, 不逐条检查预算.
    fn run_instrs(
        &mut self,
        state: &mut LinearState,
        instrs: &[Instr],
        budget: &mut usize,
        gc: &GcRegistry,
    ) -> Result<(), Error> {
        let start = state.instr;
        if start == instrs.len() {
            return Ok(());
        }
        let end = start.saturating_add(*budget).min(instrs.len());
        for instr in &instrs[start..end] {
            self.step_instr(instr, state, gc)?;
        }
        state.instr = end;
        *budget -= end - start;
        Ok(())
    }
}

impl Machine {
    fn step_instr(
        &mut self,
        instr: &Instr,
        state: &mut LinearState,
        gc: &GcRegistry,
    ) -> Result<(), Error> {
        if prim::step_specialized(instr, state, gc)? {
            return Ok(());
        }
        match instr {
            Instr::Let { slot, value } => {
                let value = eval_operand(value, state, gc)?;
                set_local(state, *slot, value);
            },
            Instr::Builtin {
                slot,
                callee,
                args,
                span,
            } => {
                let mut values = self.take_values();
                let result = eval_into(args, state, gc, &mut values)
                    .and_then(|()| self.invoke_synchronous(*callee, &values, Some(*span)));
                self.recycle_values(values);
                set_local(state, *slot, result?);
            },
            Instr::Scalar {
                slot,
                ty,
                op,
                a,
                b,
                span,
            } => {
                let value = super::scalar::eval(*ty, *op, a, b, state, gc, *span)?;
                set_local(state, *slot, value);
            },
            Instr::Prim {
                slot,
                op,
                args,
                ty,
                span,
                dead,
            } => {
                // 实参缓冲从池中取用, 原语按游标取走; 无论成败都回收.
                let mut values = self.take_values();
                let result = eval_into(args, state, gc, &mut values).and_then(|()| {
                    for slot in dead {
                        clear_local(state, *slot);
                    }
                    self.run_sync_prim(op.clone(), &mut values, ty, *span)
                });
                self.recycle_values(values);
                let value = result?;
                set_local(state, *slot, value);
            },
            Instr::GlobalLet {
                target,
                ty: _,
                value,
            } => {
                let value = eval_operand(value, state, gc)?;
                if let GlobalTarget::Named { slot, name } = target {
                    set_local(state, *slot, value.clone());
                    self.globals.insert(name.clone(), value);
                }
            },
            Instr::LetRec { bindings } => self.bind_rec_linear(bindings, state, false, gc)?,
            Instr::GlobalLetRec { bindings } => {
                self.bind_rec_linear(bindings, state, true, gc)?;
            },
            Instr::ListGet { .. }
            | Instr::ListAppend { .. }
            | Instr::DictGet { .. }
            | Instr::DictPut { .. }
            | Instr::DictLookup { .. }
            | Instr::SetHas { .. } => {
                unreachable!("专用原语已在前面处理");
            },
        }
        Ok(())
    }

    fn bind_rec_linear(
        &mut self,
        bindings: &[RecBinding],
        state: &mut LinearState,
        global: bool,
        gc: &GcRegistry,
    ) -> Result<(), Error> {
        // 递归组先建写一次单元, 让组内函数可以捕获尚未完成的同伴.
        // 回填后再把槽位与全局环境换成普通值.
        let mut fixes = HashMap::with_capacity(bindings.len());
        let mut cells = Vec::with_capacity(bindings.len());
        for binding in bindings {
            let cell: FixCell = Arc::new(OnceLock::new());
            fixes.insert(binding.slot, Arc::clone(&cell));
            cells.push(cell);
        }
        let mut closures = Vec::with_capacity(bindings.len());
        for (binding, cell) in bindings.iter().zip(&cells) {
            let function =
                state.functions.get(&binding.function).cloned().ok_or_else(|| {
                    Error::internal(format!("线性函数未注册: {}", binding.function))
                })?;
            let captures = eval_captures(&binding.captures, state, gc, Some(&fixes))?;
            let closure = closure_linear(&state.functions, &function, captures.into(), gc);
            if cell.set(closure.clone()).is_err() {
                return Err(Error::internal("递归单元被重复回填"));
            }
            closures.push(closure);
        }
        for (binding, closure) in bindings.iter().zip(closures) {
            set_local(state, binding.slot, closure.clone());
            if global {
                self.globals.insert(binding.name.clone(), closure);
            }
        }
        Ok(())
    }
}
