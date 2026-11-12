//! 任务, 定时器与睡眠原语检查.

use ksl_base::name::keywords;
use ksl_base::source::Span;
use ksl_base::types::Type;
use ksl_diagnostics::error::{ErrorKind, KslError};

use super::super::infer::InferTy;
use super::super::{Checker, TypedKind};
use crate::ast::Expr;

impl Checker {
    /// `@Spawn[函数, 实参...]`: 函数返回类型即任务返回类型.
    pub(super) fn check_spawn(
        &mut self,
        func: &Expr,
        args: &[Expr],
        span: Span,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let func = self.check_expr(func)?;
        let func_ty = self.infer.finalize(&func.ty)?;
        let Type::Fn(params, ret) = &func_ty else {
            return Err(KslError::new(
                ErrorKind::NotCallable { found: func_ty },
                func.span,
            ));
        };
        let (_, typed) = self.check_args(params, ret, args, span)?;
        Ok((
            InferTy::task(InferTy::from_concrete(ret)),
            TypedKind::Spawn {
                func: Box::new(func),
                args: typed,
            },
        ))
    }

    /// `@Join[task]`: 等待任务结束并取得结果.
    pub(super) fn check_join(
        &mut self,
        target: &Expr,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let target = self.check_expr(target)?;
        let target_ty = self.infer.finalize(&target.ty)?;
        let Some(ret) = target_ty.as_task() else {
            return Err(KslError::new(
                ErrorKind::NotTask { found: target_ty },
                target.span,
            ));
        };
        let ty = InferTy::result(
            InferTy::from_concrete(ret),
            InferTy::data(keywords().exit_reason_.clone()),
        );
        Ok((
            ty,
            TypedKind::Join {
                task: Box::new(target),
            },
        ))
    }

    /// `@CancelTimer[编号]`.
    pub(super) fn check_cancel_timer(
        &mut self,
        id: &Expr,
        _span: Span,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let id = self.check_expr_expect(id, Some(&InferTy::U64))?;
        Ok((InferTy::Bool, TypedKind::CancelTimer { id: Box::new(id) }))
    }

    /// `@Sleep[毫秒]`.
    pub(super) fn check_sleep(
        &mut self,
        millis: &Expr,
        _span: Span,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let millis = self.check_expr_expect(millis, Some(&InferTy::U64))?;
        Ok((
            InferTy::Nil,
            TypedKind::Sleep {
                millis: Box::new(millis),
            },
        ))
    }
}
