//! `@Window` 的检查规则.

use ksl_base::name::Name;
use ksl_base::source::Span;
use ksl_diagnostics::error::{ErrorKind, KslError};

use super::super::infer::InferTy;
use super::super::{Checker, TypedKind};
use crate::ast::Special;

impl Checker {
    /// 检查 `@Window`; 结果类型为 `Result[T, GraphicsError]`.
    pub(super) fn check_window(
        &mut self,
        form: &Special,
        span: Span,
        expected: Option<&InferTy>,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let Special::Window {
            width,
            height,
            title,
            options,
            body,
        } = form
        else {
            unreachable!("非 @Window 形式");
        };
        self.require_graphics_form("Window", span)?;
        let width = self.check_expr_expect(width, Some(&InferTy::I32))?;
        let height = self.check_expr_expect(height, Some(&InferTy::I32))?;
        let title = self.check_expr_expect(title, Some(&InferTy::Str))?;
        let option_ty = InferTy::data(Name::new("WindowOption"));
        let options = self.check_expr_expect(options, Some(&InferTy::list(option_ty)))?;
        let body_ty = match expected {
            Some(ty) => match self.infer.shallow(ty) {
                InferTy::Result(ok, _) => (*ok).clone(),
                _ => self.infer.fresh(span, "@Window 结果"),
            },
            None => self.infer.fresh(span, "@Window 结果"),
        };
        let body =
            self.with_scope(|checker| checker.check_expr_expect(body, Some(&body_ty)))?;
        self.infer.unify(&body_ty, &body.ty, body.span)?;
        let error_ty = InferTy::data(Name::new("GraphicsError"));
        let ty = InferTy::result(body_ty, error_ty);
        Ok((
            ty,
            TypedKind::Window {
                width: Box::new(width),
                height: Box::new(height),
                title: Box::new(title),
                options: Box::new(options),
                body: Box::new(body),
            },
        ))
    }

    /// 图形形式只在使用图形能力时可用.
    fn require_graphics_form(&self, name: &str, span: Span) -> Result<(), KslError> {
        if self.capabilities.has_graphics() {
            Ok(())
        } else {
            Err(KslError::with_subject(
                ErrorKind::CapabilityDisabled,
                span,
                name,
            ))
        }
    }
}
