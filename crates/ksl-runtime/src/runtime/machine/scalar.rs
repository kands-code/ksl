//! 标量特化指令的求值与运算.
//!
//! 操作数直接从槽位或捕获借用, 只对常量与复合操作数构造临时值.
//! 运算语义与同名内置函数一致: 整数溢出与除零仍是运行时错误, 浮点按 IEEE.

use ksl_base::source::Span;
use ksl_diagnostics::error::{ErrorKind, RuntimeError as Error};
use ksl_plan::{Operand, ScalarArith, ScalarType};
use ksl_value::value::Value;

use super::LinearState;
use super::operand::eval_ref;
use crate::runtime::gc::GcRegistry;

/// 执行一条标量指令.
pub(super) fn eval(
    ty: ScalarType,
    op: ScalarArith,
    a: &Operand,
    b: &Operand,
    state: &LinearState,
    gc: &GcRegistry,
    span: Span,
) -> Result<Value, Error> {
    let a = eval_ref(a, state, gc)?;
    let b = eval_ref(b, state, gc)?;
    match ty {
        ScalarType::I64 => i64_op(op, a.get(), b.get(), span),
        ScalarType::U64 => u64_op(op, a.get(), b.get(), span),
        ScalarType::F64 => f64_op(op, a.get(), b.get(), span),
    }
}

fn i64_op(op: ScalarArith, a: &Value, b: &Value, span: Span) -> Result<Value, Error> {
    let (Value::I64(x), Value::I64(y)) = (a, b) else {
        return Err(Error::internal("标量运算的实参不是 i64"));
    };
    let value = match op {
        ScalarArith::Add => Value::I64(checked_i64(x.checked_add(*y), span)?),
        ScalarArith::Sub => Value::I64(checked_i64(x.checked_sub(*y), span)?),
        ScalarArith::Mul => Value::I64(checked_i64(x.checked_mul(*y), span)?),
        ScalarArith::Modulo => return crate::builtin::modulo_i64_value(*x, *y, Some(span)),
        ScalarArith::Equal => Value::Bool(x == y),
        ScalarArith::Less => Value::Bool(x < y),
        ScalarArith::LessOrEqual => Value::Bool(x <= y),
        ScalarArith::Greater => Value::Bool(x > y),
        ScalarArith::GreaterOrEqual => Value::Bool(x >= y),
    };
    Ok(value)
}

fn u64_op(op: ScalarArith, a: &Value, b: &Value, span: Span) -> Result<Value, Error> {
    let (Value::U64(x), Value::U64(y)) = (a, b) else {
        return Err(Error::internal("标量运算的实参不是 u64"));
    };
    let value = match op {
        ScalarArith::Add => Value::U64(checked_u64(x.checked_add(*y), span)?),
        ScalarArith::Sub => Value::U64(checked_u64(x.checked_sub(*y), span)?),
        ScalarArith::Mul => Value::U64(checked_u64(x.checked_mul(*y), span)?),
        ScalarArith::Modulo => return crate::builtin::modulo_u64_value(*x, *y, Some(span)),
        ScalarArith::Equal => Value::Bool(x == y),
        ScalarArith::Less => Value::Bool(x < y),
        ScalarArith::LessOrEqual => Value::Bool(x <= y),
        ScalarArith::Greater => Value::Bool(x > y),
        ScalarArith::GreaterOrEqual => Value::Bool(x >= y),
    };
    Ok(value)
}

// 浮点相等按 IEEE 语义.
#[expect(clippy::float_cmp)]
fn f64_op(op: ScalarArith, a: &Value, b: &Value, _: Span) -> Result<Value, Error> {
    let (Value::F64(x), Value::F64(y)) = (a, b) else {
        return Err(Error::internal("标量运算的实参不是 f64"));
    };
    let value = match op {
        ScalarArith::Add => Value::F64(x + y),
        ScalarArith::Sub => Value::F64(x - y),
        ScalarArith::Mul => Value::F64(x * y),
        ScalarArith::Equal => Value::Bool(x == y),
        ScalarArith::Less => Value::Bool(x < y),
        ScalarArith::LessOrEqual => Value::Bool(x <= y),
        ScalarArith::Greater => Value::Bool(x > y),
        ScalarArith::GreaterOrEqual => Value::Bool(x >= y),
        ScalarArith::Modulo => return Err(Error::internal("标量运算与类型不符")),
    };
    Ok(value)
}

fn checked_i64(value: Option<i64>, span: Span) -> Result<i64, Error> {
    value.ok_or_else(|| Error::runtime(ErrorKind::IntegerOverflow, Some(span)))
}

fn checked_u64(value: Option<u64>, span: Span) -> Result<u64, Error> {
    value.ok_or_else(|| Error::runtime(ErrorKind::U64Overflow, Some(span)))
}
