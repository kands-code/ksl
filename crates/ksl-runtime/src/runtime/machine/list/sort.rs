//! 稳定归并排序的迭代推进.

use std::sync::Arc;

use ksl_base::source::Span;
use ksl_base::types::Type;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::{List, Value, list_owned};

use super::super::{Control, Kont, LinearState, ListResume, Machine, PrimArgs, SortLoop};

impl Machine {
    /// 启动稳定归并排序; 少于两个元素时直接返回原列表.
    pub(in crate::runtime::machine) fn start_sort_loop(
        &mut self,
        mut args: Vec<Value>,
        ty: &Type,
        span: Span,
    ) -> Result<(), Error> {
        let mut args = PrimArgs::new(&mut args, span);
        let list = list_owned(args.list()?);
        let function = args.next()?;
        let elem = ty
            .as_list()
            .cloned()
            .ok_or_else(|| Error::internal("ListSort 结果类型不是 List"))?;
        if list.len() < 2 {
            self.control = Control::Return(Value::List(Arc::new(list)));
            return Ok(());
        }
        let items: Vec<Value> = list.to_values().into_iter().collect();
        let len = items.len();
        self.advance_sort(Box::new(SortLoop {
            buffer: vec![Value::Nil; len],
            items,
            function,
            elem,
            width: 1,
            left_start: 0,
            left_end: 1,
            right_start: 1,
            right_end: 2.min(len),
            i: 0,
            j: 1,
            k: 0,
            span,
        }))
    }

    /// 推进归并: 需要比较时挂起, 否则复制剩余段并进入下一段.
    fn advance_sort(&mut self, frame: Box<SortLoop>) -> Result<(), Error> {
        match self.sort_call(frame)? {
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

    /// 推进归并直到需要比较; 比较函数为闭包时直接进入.
    fn sort_call(&mut self, mut frame: Box<SortLoop>) -> Result<ListResume, Error> {
        loop {
            if frame.i < frame.left_end && frame.j < frame.right_end {
                let left = frame.items[frame.i].clone();
                let right = frame.items[frame.j].clone();
                let function = frame.function.clone();
                let span = frame.span;
                if let Value::Closure(closure) = function {
                    if closure.arity != 2 {
                        return Err(Error::internal("实参个数不符"));
                    }
                    let callee = Arc::clone(&closure.function);
                    let entry_block = callee.entry;
                    let entry = &callee.blocks[entry_block.index() as usize];
                    let slot_count = entry.slot_count;
                    let mut locals = self.take_locals(slot_count);
                    locals[0] = right;
                    locals[1] = left;
                    #[cfg(debug_assertions)]
                    let defined = {
                        let mut defined = vec![false; slot_count];
                        defined[..entry.param_count].fill(true);
                        defined
                    };
                    self.kont.push(Kont::Sort(frame));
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
                self.kont.push(Kont::Sort(frame));
                self.apply_value(function, vec![right, left], Some(span))?;
                return Ok(ListResume::Control);
            }
            if frame.i < frame.left_end {
                let count = frame.left_end - frame.i;
                frame.buffer[frame.k..frame.k + count]
                    .clone_from_slice(&frame.items[frame.i..frame.left_end]);
                frame.k += count;
                frame.i = frame.left_end;
            }
            if frame.j < frame.right_end {
                let count = frame.right_end - frame.j;
                frame.buffer[frame.k..frame.k + count]
                    .clone_from_slice(&frame.items[frame.j..frame.right_end]);
                frame.k += count;
                frame.j = frame.right_end;
            }
            frame.left_start = frame.right_end;
            if frame.left_start >= frame.items.len() {
                std::mem::swap(&mut frame.items, &mut frame.buffer);
                frame.width = frame.width.saturating_mul(2);
                if frame.width >= frame.items.len() {
                    let items = std::mem::take(&mut frame.items);
                    let value = List::from_values_typed(&frame.elem, items)
                        .ok_or_else(|| Error::internal("ListSort 结果元素类型不符"))?;
                    return Ok(ListResume::Done(Value::List(Arc::new(value))));
                }
                frame.left_start = 0;
            }
            let len = frame.items.len();
            frame.left_end = (frame.left_start + frame.width).min(len);
            frame.right_start = frame.left_end;
            frame.right_end = (frame.right_start + frame.width).min(len);
            frame.i = frame.left_start;
            frame.j = frame.right_start;
            frame.k = frame.left_start;
        }
    }

    /// 比较结果: 右侧更小时先取右侧, 相等时先取左侧, 保持稳定.
    fn sort_accept(frame: &mut SortLoop, value: &Value) -> Result<(), Error> {
        let &Value::Bool(right_first) = value else {
            return Err(Error::internal("排序比较函数未返回 bool"));
        };
        if right_first {
            frame.buffer[frame.k] = frame.items[frame.j].clone();
            frame.j += 1;
        } else {
            frame.buffer[frame.k] = frame.items[frame.i].clone();
            frame.i += 1;
        }
        frame.k += 1;
        Ok(())
    }

    pub(in crate::runtime::machine) fn sort_return(
        &mut self,
        mut frame: Box<SortLoop>,
        value: &Value,
    ) -> Result<(), Error> {
        Self::sort_accept(&mut frame, value)?;
        self.advance_sort(frame)
    }

    /// 返回路径内联推进排序: 下一步是闭包调用或最终值.
    pub(in crate::runtime::machine) fn sort_resume(
        &mut self,
        mut frame: Box<SortLoop>,
        value: &Value,
    ) -> Result<ListResume, Error> {
        Self::sort_accept(&mut frame, value)?;
        self.sort_call(frame)
    }
}
