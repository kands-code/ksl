//! 绑定与条件分支检查.

use std::collections::HashSet;

use ksl_base::name::Name;
use ksl_base::source::Span;
use ksl_base::types::Type;
use ksl_diagnostics::error::{ErrorKind, KslError};
use ksl_typed::{Binder, LetPattern};

use super::super::data::check_bindable;
use super::super::infer::InferTy;
use super::super::{Checker, InferExpr, TypeTarget};
use crate::ast::{BindingTarget, Expr, ExprKind, LetTarget};

/// `@Which` 的 typed 分支与 fallback.
type WhichTyped = (InferTy, Vec<(InferExpr, InferExpr)>, Box<InferExpr>);

impl Checker {
    pub(super) fn bind_target_typed(
        &mut self,
        target: &BindingTarget,
        value: &Expr,
    ) -> Result<(Type, InferExpr), KslError> {
        if let Some(declared_expr) = &target.ty {
            let declared = self.type_from_expr(declared_expr)?;
            let expected = InferTy::from_concrete(&declared);
            let value = self.check_expr_expect(value, Some(&expected))?;
            Ok((declared, value))
        } else {
            let value = self.check_expr(value)?;
            let ty = self.infer.finalize(&value.ty)?;
            Ok((ty, value))
        }
    }

    /// 检查 `@Let` 的绑定目标并登记绑定.
    ///
    /// 值只检查一次; 解构目标在值检查完成后引入名字.
    pub(super) fn check_let_target(
        &mut self,
        target: &LetTarget,
        value: &Expr,
        span: Span,
    ) -> Result<(LetPattern<InferTy>, InferExpr), KslError> {
        match target {
            LetTarget::Binding(binding) => {
                let (ty, value) = self.bind_target_typed(binding, value)?;
                if let Some(name) = &binding.name {
                    self.bind_value(name, ty.clone())?;
                }
                Ok((
                    LetPattern::Binding(Binder {
                        name: binding.name.as_ref().map(|name| name.node.clone()),
                        ty: InferTy::from_concrete(&ty),
                    }),
                    value,
                ))
            },
            LetTarget::Pair { left, right } => {
                let left_ty = self.leaf_infer_ty(left, span)?;
                let right_ty = self.leaf_infer_ty(right, span)?;
                let expected = InferTy::pair(left_ty.clone(), right_ty.clone());
                let value = self.check_expr_expect(value, Some(&expected))?;
                self.infer.unify(&expected, &value.ty, value.span)?;
                let left_ty = self.infer.finalize(&left_ty)?;
                let right_ty = self.infer.finalize(&right_ty)?;
                let mut seen = HashSet::new();
                let left = self.bind_leaf(left, left_ty, span, &mut seen)?;
                let right = self.bind_leaf(right, right_ty, span, &mut seen)?;
                Ok((LetPattern::Pair { left, right }, value))
            },
            LetTarget::Data { head, fields } => {
                let Some(qualifier) = &head.qualifier else {
                    return Err(KslError::internal(
                        "Data 解构缺少类型限定名",
                        Some(head.name.span),
                    ));
                };
                let Some(found) = self.context.type_env.resolve(&qualifier.node) else {
                    return Err(KslError::unknown_type(&qualifier.node, qualifier.span));
                };
                let TypeTarget::Data(ty_name) = found else {
                    return Err(KslError::new(
                        ErrorKind::NotData {
                            found: found.to_type(),
                        },
                        qualifier.span,
                    ));
                };
                let info = self.visible_data(&ty_name, qualifier.span)?;
                if info.variants.len() != 1 {
                    return Err(KslError::new(
                        ErrorKind::MultiVariantFieldAccess {
                            variants: info.variants.len(),
                        },
                        qualifier.span,
                    ));
                }
                let Some((variant, field_types)) =
                    info.variants.iter().find(|(name, _)| **name == head.name.node)
                else {
                    return Err(KslError::unknown_name(&head.name.node, head.name.span));
                };
                if fields.len() != field_types.len() {
                    return Err(KslError::new(
                        ErrorKind::ArityMismatch {
                            expected: field_types.len(),
                            found: fields.len(),
                        },
                        head.name.span,
                    ));
                }
                let variant = variant.clone();
                let field_types = field_types.clone();
                let expected = InferTy::data(ty_name.clone());
                let value = self.check_expr_expect(value, Some(&expected))?;
                self.infer.unify(&expected, &value.ty, value.span)?;
                let mut seen = HashSet::new();
                let fields = fields
                    .iter()
                    .zip(&field_types)
                    .map(|(field, ty)| self.bind_leaf(field, ty.clone(), span, &mut seen))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok((
                    LetPattern::Data {
                        ty: ty_name,
                        variant,
                        fields,
                    },
                    value,
                ))
            },
        }
    }

    fn leaf_infer_ty(
        &mut self,
        target: &BindingTarget,
        span: Span,
    ) -> Result<InferTy, KslError> {
        if let Some(ty) = &target.ty {
            let ty = self.type_from_expr(ty)?;
            Ok(InferTy::from_concrete(&ty))
        } else {
            Ok(self.infer.fresh(span, "@Let 解构"))
        }
    }

    fn bind_leaf(
        &mut self,
        target: &BindingTarget,
        ty: Type,
        span: Span,
        seen: &mut HashSet<Name>,
    ) -> Result<Binder<InferTy>, KslError> {
        let leaf_span = target.name.as_ref().map_or(span, |name| name.span);
        if let Some(ty_expr) = &target.ty {
            let annotated = self.type_from_expr(ty_expr)?;
            if annotated != ty {
                return Err(KslError::new(
                    ErrorKind::TypeMismatch {
                        expected: ty,
                        found: annotated,
                    },
                    leaf_span,
                ));
            }
        }
        if let Some(name) = &target.name {
            if !seen.insert(name.node.clone()) {
                return Err(KslError::duplicate_pattern_binding(&name.node, name.span));
            }
            self.bind_value(name, ty.clone())?;
        }
        Ok(Binder {
            name: target.name.as_ref().map(|name| name.node.clone()),
            ty: InferTy::from_concrete(&ty),
        })
    }

    pub(super) fn check_which_typed(
        &mut self,
        branches: &[(Expr, Expr)],
        fallback: &Expr,
        expected: Option<&InferTy>,
        span: Span,
    ) -> Result<WhichTyped, KslError> {
        let result = expected
            .cloned()
            .unwrap_or_else(|| self.infer.fresh(span, "@Which 结果"));
        let mut all_never = true;
        let mut typed = Vec::with_capacity(branches.len());
        for (cond, value) in branches {
            if let ExprKind::Bool(value) = &cond.node {
                return Err(KslError::new(
                    ErrorKind::WhichLiteralCondition { value: *value },
                    cond.span,
                ));
            }
            let cond = self.check_expr_expect(cond, Some(&InferTy::Bool))?;
            let value = self.check_expr_expect(value, Some(&result))?;
            self.infer.unify(&result, &value.ty, value.span)?;
            if !matches!(self.infer.shallow(&value.ty), InferTy::Never) {
                all_never = false;
            }
            typed.push((cond, value));
        }
        let fallback = self.check_expr_expect(fallback, Some(&result))?;
        self.infer.unify(&result, &fallback.ty, fallback.span)?;
        if !matches!(self.infer.shallow(&fallback.ty), InferTy::Never) {
            all_never = false;
        }
        let ty = if all_never { InferTy::Never } else { result };
        Ok((ty, typed, Box::new(fallback)))
    }

    /// 登记一个局部值.
    pub(in crate::check) fn bind_value(
        &mut self,
        name: &crate::ast::Spanned<Name>,
        ty: Type,
    ) -> Result<(), KslError> {
        check_bindable(name, self.capabilities)?;
        self.env.insert(name.node.clone(), ty);
        Ok(())
    }
}
