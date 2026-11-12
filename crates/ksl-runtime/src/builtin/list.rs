//! 列表构造内置函数.

use std::sync::Arc;

use ksl_base::source::Span;
use ksl_diagnostics::error::{ErrorKind, RuntimeError as Error};
use ksl_value::args::{i64_arg, u32_arg, u64_arg};
use ksl_value::value::{List, Value};

/// 生成 i64 半开区间; 方向由端点决定, 步长为正.
///
/// # Errors
///
/// 步长为零时报运行时错误.
pub(crate) fn list_range_i64(a: &[Value], span: Option<Span>) -> Result<Value, Error> {
    let from = i64_arg(a, 0, "ListRangeI64 的起点")?;
    let to = i64_arg(a, 1, "ListRangeI64 的终点")?;
    let step = u32_arg(a, 2, "ListRangeI64 的步长")?;
    if step == 0 {
        return Err(Error::runtime(ErrorKind::InvalidRangeStep, span));
    }
    let step = i64::from(step);
    let ascending = from < to;
    let mut values = Vec::new();
    let mut current = from;
    loop {
        let in_range = if ascending { current < to } else { current > to };
        if !in_range {
            break;
        }
        values.push(current);
        let next = if ascending {
            current.checked_add(step)
        } else {
            current.checked_sub(step)
        };
        let Some(next) = next else {
            break;
        };
        current = next;
    }
    Ok(Value::List(Arc::new(List::i64s(values))))
}

/// 生成 u64 半开区间; 方向由端点决定, 步长为正.
///
/// # Errors
///
/// 步长为零时报运行时错误.
pub(crate) fn list_range_u64(a: &[Value], span: Option<Span>) -> Result<Value, Error> {
    let from = u64_arg(a, 0, "ListRangeU64 的起点")?;
    let to = u64_arg(a, 1, "ListRangeU64 的终点")?;
    let step = u32_arg(a, 2, "ListRangeU64 的步长")?;
    if step == 0 {
        return Err(Error::runtime(ErrorKind::InvalidRangeStep, span));
    }
    let step = u64::from(step);
    let ascending = from < to;
    let mut values = Vec::new();
    let mut current = from;
    loop {
        let in_range = if ascending { current < to } else { current > to };
        if !in_range {
            break;
        }
        values.push(current);
        let next = if ascending {
            current.checked_add(step)
        } else {
            current.checked_sub(step)
        };
        let Some(next) = next else {
            break;
        };
        current = next;
    }
    Ok(Value::List(Arc::new(List::u64s(values))))
}
