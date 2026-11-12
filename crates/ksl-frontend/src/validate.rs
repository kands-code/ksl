//! 语义位置校验.
//!
//! parser 只负责语法; 本阶段集中检查与类型无关的位置约束:
//! 顶层与 `@Block` 语句位置, 程序根与 `@Main` 体,
//! 以及模块级形式适用的输入来源.
//!
//! 校验不改变 AST, 也不依赖类型环境与模块依赖.

use ksl_base::source::Span;
use ksl_diagnostics::error::{ErrorKind, KslError};

use crate::ast::{Expr, ExprKind, FStrAstPart, Program, Special};

/// 输入来源; 决定模块级形式是否允许.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// 文件模块.
    Module,
    /// 交互输入.
    Repl,
    /// `run --code` 或命令行代码.
    Code,
}

/// 语法位置.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// 模块顶层.
    Top,
    /// `@Block` 与 `@Main` 体的语句位置.
    BlockStmt,
    /// 普通表达式位置.
    Expr,
}

/// 执行上下文; 决定 `@Window`, `@Detach` 与 `@Exit` 是否允许.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EvalContext {
    /// 模块初始化; 禁止 `@Detach` 与 `@Exit`.
    ModuleInit,
    /// `@Main` 体; 允许 `@Window`, `@Detach` 与 `@Exit`.
    Main,
    /// 其他执行上下文; 允许 `@Detach` 与 `@Exit`, 不允许 `@Window`.
    Execution,
    /// 函数体; 不允许 `@Window` 与 `@Exit`, `@Detach` 是否生效由运行时上下文决定.
    Function,
}

/// 位置上下文.
#[derive(Clone, Copy)]
struct Ctx {
    place: Place,
    eval: EvalContext,
}

impl Ctx {
    /// 程序顶层.
    const fn top(source: SourceKind) -> Self {
        Self {
            place: Place::Top,
            eval: match source {
                SourceKind::Module => EvalContext::ModuleInit,
                SourceKind::Repl | SourceKind::Code => EvalContext::Execution,
            },
        }
    }

    /// 普通子表达式: 退出顶层与语句位置, 继承执行上下文.
    const fn child(self) -> Self {
        Self {
            place: Place::Expr,
            ..self
        }
    }

    /// `@Block` 的语句位置.
    const fn block_stmt(self) -> Self {
        Self {
            place: Place::BlockStmt,
            ..self
        }
    }

    /// 函数体: 不在程序根; 执行上下文由调用点决定.
    const fn function() -> Self {
        Self {
            place: Place::Expr,
            eval: EvalContext::Function,
        }
    }

    /// `@Main` 体; 可包含定义语句与 `@Window`.
    const fn main_body() -> Self {
        Self {
            place: Place::BlockStmt,
            eval: EvalContext::Main,
        }
    }
}

/// 校验一段程序的语义位置约束.
///
/// # Errors
///
/// 返回首个位置错误.
pub fn validate(program: &Program, source: SourceKind) -> Result<(), KslError> {
    let ctx = Ctx::top(source);
    for expr in program.exprs() {
        validate_expr(expr, ctx, source)?;
    }
    Ok(())
}

fn validate_expr(expr: &Expr, ctx: Ctx, source: SourceKind) -> Result<(), KslError> {
    match &expr.node {
        ExprKind::List(items) => {
            for item in items {
                validate_expr(item, ctx, source)?;
            }
        },
        ExprKind::Pair(first, second) => {
            validate_expr(first, ctx, source)?;
            validate_expr(second, ctx, source)?;
        },
        ExprKind::Call { args, .. } => {
            for arg in args {
                validate_expr(arg, ctx, source)?;
            }
        },
        ExprKind::Apply { callee, args } => {
            validate_expr(callee, ctx, source)?;
            for arg in args {
                validate_expr(arg, ctx, source)?;
            }
        },
        ExprKind::FStr(parts) => {
            for part in parts {
                if let FStrAstPart::Interp { expr, .. } = part {
                    validate_expr(expr, ctx, source)?;
                }
            }
        },
        ExprKind::Special(special) => validate_special(special, expr.span, ctx, source)?,
        ExprKind::I64(_)
        | ExprKind::I32(_)
        | ExprKind::U8(_)
        | ExprKind::U32(_)
        | ExprKind::U64(_)
        | ExprKind::F32(_)
        | ExprKind::F64(_)
        | ExprKind::Char(_)
        | ExprKind::Str(_)
        | ExprKind::Bool(_)
        | ExprKind::Nil
        | ExprKind::Ident(_) => {},
    }
    Ok(())
}

fn validate_special(
    special: &Special,
    span: Span,
    ctx: Ctx,
    source: SourceKind,
) -> Result<(), KslError> {
    use Special as S;
    match special {
        S::Let { .. }
        | S::Def(_)
        | S::Fix(_)
        | S::Data { .. }
        | S::Export { .. }
        | S::Use { .. }
        | S::MainBlock(_) => validate_definition_special(special, span, ctx, source),
        S::Detach { .. }
        | S::Cancel { .. }
        | S::Channel
        | S::Close { .. }
        | S::WithRawMode { .. }
        | S::SendMessage { .. }
        | S::ReceiveMessage { .. }
        | S::SetTimerMessage { .. }
        | S::Spawn { .. }
        | S::Join { .. }
        | S::CancelTimer { .. }
        | S::Sleep { .. } => validate_concurrent_special(special, span, ctx, source),
        _ => validate_expr_special(special, span, ctx, source),
    }
}

fn validate_concurrent_special(
    special: &Special,
    span: Span,
    ctx: Ctx,
    source: SourceKind,
) -> Result<(), KslError> {
    use Special as S;
    match special {
        S::Detach { task } => {
            require(
                ctx.eval != EvalContext::ModuleInit,
                ErrorKind::DetachInModuleInit,
                span,
            )?;
            validate_expr(task, ctx.child(), source)
        },
        S::Channel => Ok(()),
        S::Close { target } => validate_expr(target, ctx.child(), source),
        S::WithRawMode { stdio, body } => {
            validate_expr(stdio, ctx.child(), source)?;
            validate_expr(body, ctx.child(), source)
        },
        S::SendMessage { sender, message } => {
            validate_expr(sender, ctx.child(), source)?;
            validate_expr(message, ctx.child(), source)
        },
        S::ReceiveMessage { receiver, timeout } => {
            validate_expr(receiver, ctx.child(), source)?;
            validate_expr(timeout, ctx.child(), source)
        },
        S::SetTimerMessage {
            sender,
            message,
            millis,
        } => {
            validate_expr(sender, ctx.child(), source)?;
            validate_expr(message, ctx.child(), source)?;
            validate_expr(millis, ctx.child(), source)
        },
        S::Spawn { func, args } => {
            validate_expr(func, ctx.child(), source)?;
            for arg in args {
                validate_expr(arg, ctx.child(), source)?;
            }
            Ok(())
        },
        S::Cancel { task: inner }
        | S::Join { task: inner }
        | S::CancelTimer { id: inner }
        | S::Sleep { millis: inner } => validate_expr(inner, ctx.child(), source),
        _ => unreachable!("非并发特殊形式"),
    }
}

fn validate_definition_special(
    special: &Special,
    span: Span,
    ctx: Ctx,
    source: SourceKind,
) -> Result<(), KslError> {
    use Special as S;
    match special {
        S::Let { value, .. } => {
            require_definition(ctx, span)?;
            validate_expr(value, ctx.child(), source)
        },
        S::Def(def) => {
            require_definition(ctx, span)?;
            validate_expr(&def.body, Ctx::function(), source)
        },
        S::Fix(defs) => {
            require_definition(ctx, span)?;
            for def in defs {
                validate_expr(&def.body, Ctx::function(), source)?;
            }
            Ok(())
        },
        S::Data { .. } => require(ctx.place == Place::Top, ErrorKind::DataNotTopLevel, span),
        S::Export { .. } => {
            require(ctx.place == Place::Top, ErrorKind::ModuleFormNotTopLevel, span)?;
            require(
                source == SourceKind::Module,
                ErrorKind::ExportOutsideModule,
                span,
            )
        },
        S::Use { .. } => {
            require(ctx.place == Place::Top, ErrorKind::ModuleFormNotTopLevel, span)
        },
        S::MainBlock(stmts) => {
            require(ctx.place == Place::Top, ErrorKind::ModuleFormNotTopLevel, span)?;
            require(source == SourceKind::Module, ErrorKind::MainOutsideModule, span)?;
            let ctx = Ctx::main_body();
            for stmt in stmts {
                validate_expr(stmt, ctx, source)?;
            }
            Ok(())
        },
        _ => unreachable!("非定义类特殊形式"),
    }
}

fn validate_expr_special(
    special: &Special,
    span: Span,
    ctx: Ctx,
    source: SourceKind,
) -> Result<(), KslError> {
    use Special as S;
    match special {
        S::Block(stmts) => {
            let inner = ctx.block_stmt();
            for stmt in stmts {
                validate_expr(stmt, inner, source)?;
            }
            Ok(())
        },
        S::Window {
            width,
            height,
            title,
            options,
            body,
        } => {
            require(
                ctx.eval == EvalContext::Main,
                ErrorKind::WindowOutsideMain,
                span,
            )?;
            let inner = ctx.child();
            validate_expr(width, inner, source)?;
            validate_expr(height, inner, source)?;
            validate_expr(title, inner, source)?;
            validate_expr(options, inner, source)?;
            validate_expr(body, inner, source)
        },
        S::If { cond, then, els } => {
            let inner = ctx.child();
            validate_expr(cond, inner, source)?;
            validate_expr(then, inner, source)?;
            validate_expr(els, inner, source)
        },
        S::Which { branches, fallback } => {
            let inner = ctx.child();
            for (cond, value) in branches {
                validate_expr(cond, inner, source)?;
                validate_expr(value, inner, source)?;
            }
            validate_expr(fallback, inner, source)
        },
        S::Fn { body, .. } => validate_expr(body, Ctx::function(), source),
        S::Exit { code } => {
            require(
                matches!(ctx.eval, EvalContext::Main | EvalContext::Execution),
                ErrorKind::ExitOutsideExecution,
                span,
            )?;
            validate_expr(code, ctx.child(), source)
        },
        S::DataGet { value, index } => {
            let inner = ctx.child();
            validate_expr(value, inner, source)?;
            validate_expr(index, inner, source)
        },
        S::Match { value, arms } => {
            let inner = ctx.child();
            validate_expr(value, inner, source)?;
            for arm in arms {
                validate_expr(&arm.body, inner, source)?;
            }
            Ok(())
        },
        S::ListOp { args, .. }
        | S::PairOp { args, .. }
        | S::DictOp { args, .. }
        | S::SetOp { args, .. }
        | S::OptionOp { args, .. } => {
            for arg in args {
                validate_expr(arg, ctx.child(), source)?;
            }
            Ok(())
        },
        S::Dict { entries } => {
            for entry in entries {
                validate_expr(entry, ctx.child(), source)?;
            }
            Ok(())
        },
        S::Set { items } => {
            for item in items {
                validate_expr(item, ctx.child(), source)?;
            }
            Ok(())
        },
        S::Assert { cond, message } => {
            let inner = ctx.child();
            validate_expr(cond, inner, source)?;
            validate_expr(message, inner, source)
        },
        S::Panic { message } | S::Todo { message } | S::Unreachable { message } => {
            validate_expr(message, ctx.child(), source)
        },
        _ => unreachable!("未分类的特殊形式"),
    }
}

/// 定义形式只允许顶层或 `@Block` 语句位置.
fn require_definition(ctx: Ctx, span: Span) -> Result<(), KslError> {
    require(
        matches!(ctx.place, Place::Top | Place::BlockStmt),
        ErrorKind::DefinitionNotAllowed,
        span,
    )
}

/// 条件不成立时报错.
fn require(condition: bool, kind: ErrorKind, span: Span) -> Result<(), KslError> {
    if condition {
        Ok(())
    } else {
        Err(KslError::new(kind, span))
    }
}
