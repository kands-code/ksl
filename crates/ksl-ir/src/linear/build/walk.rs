//! CPS 树的线性化遍历与基本块终结.

use ksl_base::fail::FailKind;
use ksl_base::source::Span;
use ksl_base::types::Type;

use super::rewrite::pattern_params;
use super::{Builder, Node, Scope, Task};
use crate::cps::{Binder, Binding, Cont, ContId, Cps, EvalKind, MatchArmIr, PrimOp, Value};
use crate::linear::model::{BlockId, GlobalTarget, Instr, MatchArm, Target, Terminator};

impl Builder<'_> {
    /// 线性化一棵 CPS 树.
    ///
    /// 待处理节点放在显式栈上.
    /// 单链在循环内推进, 分支与续延体作为新任务入栈.
    /// 块编号按任务处理顺序分配, 与调用栈深度无关.
    pub(super) fn linearize(&mut self, cps: &Cps, block: BlockId, scope: &Scope) {
        let mut pending = vec![Task {
            cps,
            block,
            scope: scope.clone(),
        }];
        while let Some(task) = pending.pop() {
            self.walk(task.cps, task.block, task.scope, &mut pending);
        }
    }

    /// 推进一条 CPS 单链; 遇到分支或续延时把后续节点压栈.
    fn walk<'ir>(
        &mut self,
        cps: &'ir Cps,
        block: BlockId,
        mut scope: Scope,
        pending: &mut Vec<Task<'ir>>,
    ) {
        let mut current = cps;
        loop {
            match current {
                Cps::Jump { cont, value } => {
                    self.finish_jump(block, &scope, *cont, value);
                    return;
                },
                Cps::TailCall { callee, args, span } => {
                    self.finish_tail_call(block, &scope, callee, args, *span);
                    return;
                },
                Cps::Call {
                    callee,
                    args,
                    cont,
                    span,
                } => {
                    let node = Node {
                        block,
                        scope: &scope,
                        pending,
                    };
                    self.finish_call(node, callee, args, cont, *span);
                    return;
                },
                Cps::Prim {
                    op,
                    args,
                    ty,
                    cont,
                    span,
                } => {
                    let node = Node {
                        block,
                        scope: &scope,
                        pending,
                    };
                    self.finish_prim(node, op.clone(), args, ty, cont, *span);
                    return;
                },
                Cps::If { cond, then, els } => {
                    self.finish_if(block, &scope, pending, cond, then, els);
                    return;
                },
                Cps::Match { value, arms } => {
                    self.finish_match(block, &scope, pending, value, arms);
                    return;
                },
                Cps::Exit(value) => {
                    self.finish_exit(block, &scope, value);
                    return;
                },
                Cps::Halt => {
                    self.finish_block(block, Terminator::Halt);
                    return;
                },
                Cps::Fail {
                    kind,
                    message,
                    span,
                } => {
                    self.finish_fail(block, &scope, *kind, message, *span);
                    return;
                },
                _ => {
                    let (next, next_scope) = self.advance(current, block, &scope, pending);
                    current = next;
                    scope = next_scope;
                },
            }
        }
    }

    /// 推进非终止节点; 返回后继节点与更新后的作用域.
    fn advance<'ir>(
        &mut self,
        cps: &'ir Cps,
        block: BlockId,
        scope: &Scope,
        pending: &mut Vec<Task<'ir>>,
    ) -> (&'ir Cps, Scope) {
        match cps {
            Cps::Let {
                target,
                value,
                body,
            } => {
                let mut next = scope.clone();
                let slot = self.alloc_local(block, target, &mut next);
                let value = self.operand(value, block, scope);
                self.emit(block, Instr::Let { slot, value });
                (body.as_ref(), next)
            },
            Cps::GlobalLet {
                name,
                ty,
                value,
                body,
            } => {
                let value = self.operand(value, block, scope);
                let mut next = scope.clone();
                let target = match &name {
                    Some(name) => {
                        let binder = Binder {
                            target: Binding::Named(name.clone()),
                            ty: ty.clone(),
                        };
                        let slot = self.alloc_local(block, &binder, &mut next);
                        GlobalTarget::Named {
                            slot,
                            name: name.clone(),
                        }
                    },
                    None => GlobalTarget::Discard,
                };
                self.emit(
                    block,
                    Instr::GlobalLet {
                        target,
                        ty: ty.clone(),
                        value,
                    },
                );
                (body.as_ref(), next)
            },
            Cps::LetRec { bindings, body } => {
                let mut next = scope.clone();
                let rec = self.rec_bindings(bindings, block, &mut next);
                self.emit(block, Instr::LetRec { bindings: rec });
                (body.as_ref(), next)
            },
            Cps::GlobalLetRec { bindings, body } => {
                let mut next = scope.clone();
                let rec = self.rec_bindings(bindings, block, &mut next);
                self.emit(block, Instr::GlobalLetRec { bindings: rec });
                (body.as_ref(), next)
            },
            Cps::Eval {
                op,
                args,
                target,
                body,
                span,
            } => {
                let args = self.operands(args, block, scope);
                let mut next = scope.clone();
                let slot = self.alloc_local(block, target, &mut next);
                match op {
                    EvalKind::Builtin(callee) => {
                        self.emit_builtin(block, slot, *callee, args, *span);
                    },
                    EvalKind::Prim { op, ty } => self.emit(
                        block,
                        Instr::Prim {
                            slot,
                            op: op.clone(),
                            args,
                            ty: ty.clone(),
                            span: *span,
                            dead: Vec::new(),
                        },
                    ),
                }
                (body.as_ref(), next)
            },
            Cps::LetCont { cont, body } => {
                let entry = self.cont_block(cont, scope, pending);
                self.cont_blocks.insert(cont.id, entry);
                (body.as_ref(), scope.clone())
            },
            _ => unreachable!("终止节点不在单链推进中处理"),
        }
    }

    /// 结束基本块: 把值交给续延; `RETURN` 表示返回.
    fn finish_jump(&mut self, block: BlockId, scope: &Scope, cont: ContId, value: &Value) {
        if cont == ContId::RETURN {
            let value = self.operand(value, block, scope);
            self.finish_block(block, Terminator::Return { value });
            return;
        }
        let target = self
            .cont_blocks
            .get(&cont)
            .copied()
            .unwrap_or_else(|| panic!("线性化不变量: 续延 {cont} 尚未绑定"));
        let value = self.operand(value, block, scope);
        self.finish_block(
            block,
            Terminator::Jump {
                target,
                args: vec![value],
            },
        );
    }

    fn finish_tail_call(
        &mut self,
        block: BlockId,
        scope: &Scope,
        callee: &Value,
        args: &[Value],
        span: Span,
    ) {
        let callee = self.operand(callee, block, scope);
        let args = self.operands(args, block, scope);
        self.finish_block(block, Terminator::TailCall { callee, args, span });
    }

    fn finish_call<'ir>(
        &mut self,
        node: Node<'ir, '_>,
        callee: &Value,
        args: &[Value],
        cont: &'ir Cont,
        span: Span,
    ) {
        let Node {
            block,
            scope,
            pending,
        } = node;
        let target = self.cont_block(cont, scope, pending);
        let callee = self.operand(callee, block, scope);
        let args = self.operands(args, block, scope);
        self.finish_block(
            block,
            Terminator::Call {
                callee,
                args,
                target,
                live: Vec::new(),
                span,
            },
        );
    }

    fn finish_prim<'ir>(
        &mut self,
        node: Node<'ir, '_>,
        op: PrimOp,
        args: &[Value],
        ty: &Type,
        cont: &'ir Cont,
        span: Span,
    ) {
        let Node {
            block,
            scope,
            pending,
        } = node;
        let target = self.cont_block(cont, scope, pending);
        let args = self.operands(args, block, scope);
        self.finish_block(
            block,
            Terminator::Prim {
                op,
                args,
                ty: ty.clone(),
                target,
                live: Vec::new(),
                span,
            },
        );
    }

    fn finish_if<'ir>(
        &mut self,
        block: BlockId,
        scope: &Scope,
        pending: &mut Vec<Task<'ir>>,
        cond: &Value,
        then: &'ir Cps,
        els: &'ir Cps,
    ) {
        let cond = self.operand(cond, block, scope);
        let then_block = self.new_block(&[], &mut scope.clone());
        let els_block = self.new_block(&[], &mut scope.clone());
        // 分支按源码顺序处理; 栈后进先出, 故先压 else.
        pending.push(Task {
            cps: els,
            block: els_block,
            scope: scope.clone(),
        });
        pending.push(Task {
            cps: then,
            block: then_block,
            scope: scope.clone(),
        });
        self.finish_block(
            block,
            Terminator::If {
                cond,
                then: Target {
                    block: then_block,
                    args: Vec::new(),
                },
                els: Target {
                    block: els_block,
                    args: Vec::new(),
                },
            },
        );
    }

    fn finish_match<'ir>(
        &mut self,
        block: BlockId,
        scope: &Scope,
        pending: &mut Vec<Task<'ir>>,
        value: &Value,
        arms: &'ir [MatchArmIr],
    ) {
        let value = self.operand(value, block, scope);
        let mut lowered = Vec::with_capacity(arms.len());
        let mut tasks = Vec::with_capacity(arms.len());
        for arm in arms {
            let params = pattern_params(&arm.pattern);
            let mut inner = scope.clone();
            let target = self.new_block(&params, &mut inner);
            lowered.push(MatchArm {
                pattern: arm.pattern.clone(),
                target,
                live: Vec::new(),
            });
            tasks.push(Task {
                cps: arm.body.as_ref(),
                block: target,
                scope: inner,
            });
        }
        // 分支按源码顺序处理; 栈后进先出, 故倒序压入.
        pending.extend(tasks.into_iter().rev());
        self.finish_block(
            block,
            Terminator::Match {
                value,
                arms: lowered,
            },
        );
    }

    fn finish_exit(&mut self, block: BlockId, scope: &Scope, value: &Value) {
        let value = self.operand(value, block, scope);
        self.finish_block(block, Terminator::Exit { value });
    }

    fn finish_fail(
        &mut self,
        block: BlockId,
        scope: &Scope,
        kind: FailKind,
        message: &Value,
        span: Span,
    ) {
        let message = self.operand(message, block, scope);
        self.finish_block(
            block,
            Terminator::Fail {
                kind,
                message,
                span,
            },
        );
    }

    /// 为新续延分配入口块, 并把续延体排入待处理任务.
    fn cont_block<'ir>(
        &mut self,
        cont: &'ir Cont,
        scope: &Scope,
        pending: &mut Vec<Task<'ir>>,
    ) -> BlockId {
        let mut inner = scope.clone();
        let entry = self.new_block(&cont.params, &mut inner);
        pending.push(Task {
            cps: cont.body.as_ref(),
            block: entry,
            scope: inner,
        });
        entry
    }
}
