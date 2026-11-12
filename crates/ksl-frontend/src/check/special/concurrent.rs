//! 任务, Channel 与 Stdio 相关特殊形式的检查.

use ksl_base::name::keywords;
use ksl_base::source::Span;
use ksl_base::types::Type;
use ksl_diagnostics::error::{ErrorKind, KslError};

use super::super::infer::InferTy;
use super::super::{Checker, InferExpr, TypedKind};
use crate::ast::Expr;

impl Checker {
    /// 检查 `@Detach`.
    pub(super) fn check_detach(
        &mut self,
        task: &Expr,
        span: Span,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let task = self.check_task_expr(task, span)?;
        Ok((
            InferTy::Nil,
            TypedKind::Detach {
                task: Box::new(task),
            },
        ))
    }

    /// 检查 `@Cancel`.
    pub(super) fn check_cancel(
        &mut self,
        task: &Expr,
        span: Span,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let task = self.check_task_expr(task, span)?;
        Ok((
            InferTy::Bool,
            TypedKind::Cancel {
                task: Box::new(task),
            },
        ))
    }

    /// 检查 `@Channel[]`.
    pub(super) fn check_channel(&mut self, span: Span) -> (InferTy, TypedKind) {
        let elem = self.infer.fresh(span, "@Channel 消息");
        (
            InferTy::pair(InferTy::sender(elem.clone()), InferTy::receiver(elem)),
            TypedKind::Channel,
        )
    }

    /// 检查 `@Close`.
    pub(super) fn check_close(
        &mut self,
        target: &Expr,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let target = self.check_expr(target)?;
        let ty = self.infer.finalize(&target.ty)?;
        if !matches!(ty, Type::Sender(_) | Type::Receiver(_)) {
            return Err(KslError::new(
                ErrorKind::NotChannelEndpoint { found: ty },
                target.span,
            ));
        }
        Ok((
            InferTy::Nil,
            TypedKind::Close {
                target: Box::new(target),
            },
        ))
    }

    /// 检查 `@WithRawMode`.
    pub(super) fn check_with_raw_mode(
        &mut self,
        stdio: &Expr,
        body: &Expr,
        span: Span,
        expected: Option<&InferTy>,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let stdio_ty = InferTy::Opaque(keywords().stdio_.clone());
        let stdio = self.check_expr_expect(stdio, Some(&stdio_ty))?;
        let result = self.infer.fresh(span, "@WithRawMode 结果");
        let ty =
            InferTy::result(result.clone(), InferTy::data(keywords().stdio_error_.clone()));
        self.unify_expected(expected, &ty, span)?;
        let body = self.check_expr_expect(body, Some(&result))?;
        self.infer.unify(&result, &body.ty, body.span)?;
        Ok((
            ty,
            TypedKind::WithRawMode {
                stdio: Box::new(stdio),
                body: Box::new(body),
            },
        ))
    }

    /// 检查 `@Send[sender, message]`.
    pub(super) fn check_send_message(
        &mut self,
        sender: &Expr,
        message: &Expr,
        span: Span,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let elem = self.infer.fresh(span, "@Send 消息");
        let sender = self.check_expr_expect(sender, Some(&InferTy::sender(elem.clone())))?;
        let message = self.check_expr_expect(message, Some(&elem))?;
        Ok((
            InferTy::result(InferTy::Nil, InferTy::data(keywords().channel_error_.clone())),
            TypedKind::SendMessage {
                sender: Box::new(sender),
                message: Box::new(message),
            },
        ))
    }

    /// 检查 `@Receive[receiver, timeout]`.
    pub(super) fn check_receive_message(
        &mut self,
        receiver: &Expr,
        timeout: &Expr,
        span: Span,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let elem = self.infer.fresh(span, "@Receive 消息");
        let receiver =
            self.check_expr_expect(receiver, Some(&InferTy::receiver(elem.clone())))?;
        let timeout = self.check_expr_expect(timeout, Some(&InferTy::option(InferTy::U64)))?;
        Ok((
            InferTy::result(
                InferTy::option(elem),
                InferTy::data(keywords().channel_error_.clone()),
            ),
            TypedKind::ReceiveMessage {
                receiver: Box::new(receiver),
                timeout: Box::new(timeout),
            },
        ))
    }

    /// 检查 `@SetTimer[sender, message, millis]`.
    pub(super) fn check_set_timer_message(
        &mut self,
        sender: &Expr,
        message: &Expr,
        millis: &Expr,
        span: Span,
    ) -> Result<(InferTy, TypedKind), KslError> {
        let elem = self.infer.fresh(span, "@SetTimer 消息");
        let sender = self.check_expr_expect(sender, Some(&InferTy::sender(elem.clone())))?;
        let message = self.check_expr_expect(message, Some(&elem))?;
        let millis = self.check_expr_expect(millis, Some(&InferTy::U64))?;
        Ok((
            InferTy::option(InferTy::U64),
            TypedKind::SetTimerMessage {
                sender: Box::new(sender),
                message: Box::new(message),
                millis: Box::new(millis),
            },
        ))
    }

    fn check_task_expr(&mut self, task: &Expr, span: Span) -> Result<InferExpr, KslError> {
        let ret = self.infer.fresh(span, "Task 返回");
        self.check_expr_expect(task, Some(&InferTy::task(ret)))
    }
}
