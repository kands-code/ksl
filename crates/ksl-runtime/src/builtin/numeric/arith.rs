//! 整数与浮点算术.

use ksl_base::source::Span;
use ksl_diagnostics::error::{ErrorKind, RuntimeError as Error};
use ksl_value::args::u32_arg;
use ksl_value::value::{Value, option_none, option_some};

use super::{
    f32_1, f32_2, f32_3, f64_1, f64_2, f64_3, i32_1, i32_2, i32_3, i64_1, i64_2, i64_3, u8_2,
    u8_3, u32_2, u32_3, u64_2, u64_3,
};

/// 整数二元运算的通用实现: 溢出报 ksl 级错误.
pub(crate) fn i64_bin(
    args: &[Value],
    f: fn(i64, i64) -> Option<i64>,
    span: Option<Span>,
) -> Result<Value, Error> {
    let (a, b) = i64_2(args)?;
    let value = f(a, b).ok_or_else(|| Error::runtime(ErrorKind::IntegerOverflow, span))?;
    Ok(Value::I64(value))
}

/// i32 二元运算的通用实现: 溢出报 ksl 级错误.
pub(crate) fn i32_bin(
    args: &[Value],
    f: fn(i32, i32) -> Option<i32>,
    span: Option<Span>,
) -> Result<Value, Error> {
    let (a, b) = i32_2(args)?;
    let value = f(a, b).ok_or_else(|| Error::runtime(ErrorKind::I32Overflow, span))?;
    Ok(Value::I32(value))
}

/// u8 二元运算的通用实现.
pub(crate) fn u8_bin(
    args: &[Value],
    f: fn(u8, u8) -> Option<u8>,
    span: Option<Span>,
) -> Result<Value, Error> {
    let (a, b) = u8_2(args)?;
    let value = f(a, b).ok_or_else(|| Error::runtime(ErrorKind::U8Overflow, span))?;
    Ok(Value::U8(value))
}

/// u32 二元运算的通用实现.
pub(crate) fn u32_bin(
    args: &[Value],
    f: fn(u32, u32) -> Option<u32>,
    span: Option<Span>,
) -> Result<Value, Error> {
    let (a, b) = u32_2(args)?;
    let value = f(a, b).ok_or_else(|| Error::runtime(ErrorKind::U32Overflow, span))?;
    Ok(Value::U32(value))
}

/// u64 二元运算的通用实现.
pub(crate) fn u64_bin(
    args: &[Value],
    f: fn(u64, u64) -> Option<u64>,
    span: Option<Span>,
) -> Result<Value, Error> {
    let (a, b) = u64_2(args)?;
    let value = f(a, b).ok_or_else(|| Error::runtime(ErrorKind::U64Overflow, span))?;
    Ok(Value::U64(value))
}

/// i64 全函数二元运算的通用实现.
pub(crate) fn i64_total_bin(args: &[Value], f: fn(i64, i64) -> i64) -> Result<Value, Error> {
    let (a, b) = i64_2(args)?;
    Ok(Value::I64(f(a, b)))
}

/// i32 全函数二元运算的通用实现.
pub(crate) fn i32_total_bin(args: &[Value], f: fn(i32, i32) -> i32) -> Result<Value, Error> {
    let (a, b) = i32_2(args)?;
    Ok(Value::I32(f(a, b)))
}

/// u8 全函数二元运算的通用实现.
pub(crate) fn u8_total_bin(args: &[Value], f: fn(u8, u8) -> u8) -> Result<Value, Error> {
    let (a, b) = u8_2(args)?;
    Ok(Value::U8(f(a, b)))
}

/// u32 全函数二元运算的通用实现.
pub(crate) fn u32_total_bin(args: &[Value], f: fn(u32, u32) -> u32) -> Result<Value, Error> {
    let (a, b) = u32_2(args)?;
    Ok(Value::U32(f(a, b)))
}

/// u64 全函数二元运算的通用实现.
pub(crate) fn u64_total_bin(args: &[Value], f: fn(u64, u64) -> u64) -> Result<Value, Error> {
    let (a, b) = u64_2(args)?;
    Ok(Value::U64(f(a, b)))
}

/// i64 检查二元运算的通用实现.
pub(crate) fn i64_checked_bin(
    args: &[Value],
    f: fn(i64, i64) -> Option<i64>,
) -> Result<Value, Error> {
    let (a, b) = i64_2(args)?;
    Ok(f(a, b).map_or_else(option_none, |value| option_some(Value::I64(value))))
}

/// i32 检查二元运算的通用实现.
pub(crate) fn i32_checked_bin(
    args: &[Value],
    f: fn(i32, i32) -> Option<i32>,
) -> Result<Value, Error> {
    let (a, b) = i32_2(args)?;
    Ok(f(a, b).map_or_else(option_none, |value| option_some(Value::I32(value))))
}

/// u8 检查二元运算的通用实现.
pub(crate) fn u8_checked_bin(
    args: &[Value],
    f: fn(u8, u8) -> Option<u8>,
) -> Result<Value, Error> {
    let (a, b) = u8_2(args)?;
    Ok(f(a, b).map_or_else(option_none, |value| option_some(Value::U8(value))))
}

/// u32 检查二元运算的通用实现.
pub(crate) fn u32_checked_bin(
    args: &[Value],
    f: fn(u32, u32) -> Option<u32>,
) -> Result<Value, Error> {
    let (a, b) = u32_2(args)?;
    Ok(f(a, b).map_or_else(option_none, |value| option_some(Value::U32(value))))
}

/// u64 检查二元运算的通用实现.
pub(crate) fn u64_checked_bin(
    args: &[Value],
    f: fn(u64, u64) -> Option<u64>,
) -> Result<Value, Error> {
    let (a, b) = u64_2(args)?;
    Ok(f(a, b).map_or_else(option_none, |value| option_some(Value::U64(value))))
}

/// 向下取整除法: 商向负无穷取整.
pub(crate) fn floor_div(a: i64, b: i64) -> Option<i64> {
    let quot = a.checked_div(b)?;
    if a % b != 0 && ((a < 0) != (b < 0)) {
        quot.checked_sub(1)
    } else {
        Some(quot)
    }
}

/// 取模, 符号随除数.
///
/// 先取截断余数, 再按除数符号调整; 不经过可能溢出的商.
pub(crate) fn floor_mod(a: i64, b: i64) -> Option<i64> {
    if b == 0 {
        return None;
    }
    let remainder = a.wrapping_rem(b);
    if remainder != 0 && ((remainder < 0) != (b < 0)) {
        Some(remainder + b)
    } else {
        Some(remainder)
    }
}

pub(crate) fn add_i64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    i64_bin(a, i64::checked_add, s)
}
pub(crate) fn subtract_i64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    i64_bin(a, i64::checked_sub, s)
}
pub(crate) fn negate_i64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let value = i64_1(a)?
        .checked_neg()
        .ok_or_else(|| Error::runtime(ErrorKind::IntegerOverflow, s))?;
    Ok(Value::I64(value))
}
pub(crate) fn multiply_i64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    i64_bin(a, i64::checked_mul, s)
}
pub(crate) fn quotient_i64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = i64_2(a)?;
    if y == 0 {
        return Err(Error::runtime(ErrorKind::DivisionByZero, s));
    }
    let value = x
        .checked_div(y)
        .ok_or_else(|| Error::runtime(ErrorKind::IntegerOverflow, s))?;
    Ok(Value::I64(value))
}
pub(crate) fn divide_i64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = i64_2(a)?;
    if y == 0 {
        return Err(Error::runtime(ErrorKind::DivisionByZero, s));
    }
    let value = floor_div(x, y).ok_or_else(|| Error::runtime(ErrorKind::IntegerOverflow, s))?;
    Ok(Value::I64(value))
}
pub(crate) fn remainder_i64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = i64_2(a)?;
    if y == 0 {
        return Err(Error::runtime(ErrorKind::DivisionByZero, s));
    }
    Ok(Value::I64(x.wrapping_rem(y)))
}
/// i64 取模结果; 除数非零, 符号随除数.
pub(crate) fn modulo_i64_value(x: i64, y: i64, span: Option<Span>) -> Result<Value, Error> {
    let value =
        floor_mod(x, y).ok_or_else(|| Error::runtime(ErrorKind::DivisionByZero, span))?;
    Ok(Value::I64(value))
}

pub(crate) fn modulo_i64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = i64_2(a)?;
    modulo_i64_value(x, y, s)
}

pub(crate) fn add_i32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    i32_bin(a, i32::checked_add, s)
}
pub(crate) fn subtract_i32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    i32_bin(a, i32::checked_sub, s)
}
pub(crate) fn negate_i32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let value = i32_1(a)?
        .checked_neg()
        .ok_or_else(|| Error::runtime(ErrorKind::I32Overflow, s))?;
    Ok(Value::I32(value))
}
pub(crate) fn multiply_i32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    i32_bin(a, i32::checked_mul, s)
}
pub(crate) fn quotient_i32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = i32_2(a)?;
    if y == 0 {
        return Err(Error::runtime(ErrorKind::DivisionByZero, s));
    }
    let value = x
        .checked_div(y)
        .ok_or_else(|| Error::runtime(ErrorKind::I32Overflow, s))?;
    Ok(Value::I32(value))
}
pub(crate) fn divide_i32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = i32_2(a)?;
    if y == 0 {
        return Err(Error::runtime(ErrorKind::DivisionByZero, s));
    }
    // 商在 i64 中计算, 再检查是否超出 i32 范围.
    let quotient = floor_div(i64::from(x), i64::from(y))
        .ok_or_else(|| Error::runtime(ErrorKind::I32Overflow, s))?;
    let value =
        i32::try_from(quotient).map_err(|_| Error::runtime(ErrorKind::I32Overflow, s))?;
    Ok(Value::I32(value))
}
pub(crate) fn remainder_i32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = i32_2(a)?;
    if y == 0 {
        return Err(Error::runtime(ErrorKind::DivisionByZero, s));
    }
    Ok(Value::I32(x.wrapping_rem(y)))
}
pub(crate) fn modulo_i32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = i32_2(a)?;
    if y == 0 {
        return Err(Error::runtime(ErrorKind::DivisionByZero, s));
    }
    let value = floor_mod(i64::from(x), i64::from(y))
        .ok_or_else(|| Error::runtime(ErrorKind::DivisionByZero, s))?;
    let value = i32::try_from(value).expect("带号余数的绝对值小于除数");
    Ok(Value::I32(value))
}

pub(crate) fn add_u8(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    u8_bin(a, u8::checked_add, s)
}
pub(crate) fn subtract_u8(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    u8_bin(a, u8::checked_sub, s)
}
pub(crate) fn multiply_u8(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    u8_bin(a, u8::checked_mul, s)
}
pub(crate) fn divide_u8(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = u8_2(a)?;
    let value = x
        .checked_div(y)
        .ok_or_else(|| Error::runtime(ErrorKind::DivisionByZero, s))?;
    Ok(Value::U8(value))
}
pub(crate) fn modulo_u8(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = u8_2(a)?;
    let value = x
        .checked_rem(y)
        .ok_or_else(|| Error::runtime(ErrorKind::DivisionByZero, s))?;
    Ok(Value::U8(value))
}

pub(crate) fn add_u32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    u32_bin(a, u32::checked_add, s)
}
pub(crate) fn subtract_u32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    u32_bin(a, u32::checked_sub, s)
}
pub(crate) fn multiply_u32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    u32_bin(a, u32::checked_mul, s)
}
pub(crate) fn divide_u32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = u32_2(a)?;
    let value = x
        .checked_div(y)
        .ok_or_else(|| Error::runtime(ErrorKind::DivisionByZero, s))?;
    Ok(Value::U32(value))
}
pub(crate) fn modulo_u32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = u32_2(a)?;
    let value = x
        .checked_rem(y)
        .ok_or_else(|| Error::runtime(ErrorKind::DivisionByZero, s))?;
    Ok(Value::U32(value))
}

pub(crate) fn add_u64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    u64_bin(a, u64::checked_add, s)
}
pub(crate) fn subtract_u64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    u64_bin(a, u64::checked_sub, s)
}
pub(crate) fn multiply_u64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    u64_bin(a, u64::checked_mul, s)
}
pub(crate) fn divide_u64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = u64_2(a)?;
    let value = x
        .checked_div(y)
        .ok_or_else(|| Error::runtime(ErrorKind::DivisionByZero, s))?;
    Ok(Value::U64(value))
}
/// u64 取模结果; 除数非零.
pub(crate) fn modulo_u64_value(x: u64, y: u64, span: Option<Span>) -> Result<Value, Error> {
    let value = x
        .checked_rem(y)
        .ok_or_else(|| Error::runtime(ErrorKind::DivisionByZero, span))?;
    Ok(Value::U64(value))
}

pub(crate) fn modulo_u64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let (x, y) = u64_2(a)?;
    modulo_u64_value(x, y, s)
}

pub(crate) fn add_f64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f64_2(a)?;
    Ok(Value::F64(x + y))
}
pub(crate) fn subtract_f64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f64_2(a)?;
    Ok(Value::F64(x - y))
}
pub(crate) fn negate_f64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let x = f64_1(a)?;
    Ok(Value::F64(-x))
}
pub(crate) fn multiply_f64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f64_2(a)?;
    Ok(Value::F64(x * y))
}
pub(crate) fn divide_f64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f64_2(a)?;
    Ok(Value::F64(x / y))
}
pub(crate) fn add_f32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f32_2(a)?;
    Ok(Value::F32(x + y))
}
pub(crate) fn subtract_f32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f32_2(a)?;
    Ok(Value::F32(x - y))
}
pub(crate) fn negate_f32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let x = f32_1(a)?;
    Ok(Value::F32(-x))
}
pub(crate) fn multiply_f32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f32_2(a)?;
    Ok(Value::F32(x * y))
}
pub(crate) fn divide_f32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f32_2(a)?;
    Ok(Value::F32(x / y))
}

pub(crate) fn remainder_f64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f64_2(a)?;
    Ok(Value::F64(x % y))
}

pub(crate) fn modulo_f64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f64_2(a)?;
    Ok(Value::F64(x.rem_euclid(y)))
}

pub(crate) fn remainder_f32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f32_2(a)?;
    Ok(Value::F32(x % y))
}

pub(crate) fn modulo_f32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = f32_2(a)?;
    Ok(Value::F32(x.rem_euclid(y)))
}

pub(crate) fn abs_i64(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let x = i64_1(a)?;
    let value = x
        .checked_abs()
        .ok_or_else(|| Error::runtime(ErrorKind::IntegerOverflow, s))?;
    Ok(Value::I64(value))
}

pub(crate) fn abs_i32(a: &[Value], s: Option<Span>) -> Result<Value, Error> {
    let x = i32_1(a)?;
    let value = x
        .checked_abs()
        .ok_or_else(|| Error::runtime(ErrorKind::I32Overflow, s))?;
    Ok(Value::I32(value))
}

macro_rules! minmax_impl {
    ($variant:ident, $get:ident, $min:ident, $max:ident) => {
        pub(crate) fn $min(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
            let (left, right) = $get(a)?;
            Ok(Value::$variant(left.min(right)))
        }

        pub(crate) fn $max(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
            let (left, right) = $get(a)?;
            Ok(Value::$variant(left.max(right)))
        }
    };
}

minmax_impl!(I64, i64_2, min_i64, max_i64);
minmax_impl!(I32, i32_2, min_i32, max_i32);
minmax_impl!(U8, u8_2, min_u8, max_u8);
minmax_impl!(U32, u32_2, min_u32, max_u32);
minmax_impl!(U64, u64_2, min_u64, max_u64);
minmax_impl!(F64, f64_2, min_f64, max_f64);
minmax_impl!(F32, f32_2, min_f32, max_f32);

macro_rules! sign_impl {
    ($variant:ident, $get:ident, $name:ident) => {
        pub(crate) fn $name(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
            Ok(Value::$variant($get(a)?.signum()))
        }
    };
}

sign_impl!(I64, i64_1, sign_i64);
sign_impl!(I32, i32_1, sign_i32);
sign_impl!(F64, f64_1, sign_f64);
sign_impl!(F32, f32_1, sign_f32);

macro_rules! clamp_int_impl {
    ($variant:ident, $get:ident, $name:ident) => {
        pub(crate) fn $name(a: &[Value], span: Option<Span>) -> Result<Value, Error> {
            let (value, low, high) = $get(a)?;
            if low > high {
                return Err(Error::runtime(ErrorKind::InvalidClampRange, span));
            }
            let clamped = if value < low {
                low
            } else if value > high {
                high
            } else {
                value
            };
            Ok(Value::$variant(clamped))
        }
    };
}

clamp_int_impl!(I64, i64_3, clamp_i64);
clamp_int_impl!(I32, i32_3, clamp_i32);
clamp_int_impl!(U8, u8_3, clamp_u8);
clamp_int_impl!(U32, u32_3, clamp_u32);
clamp_int_impl!(U64, u64_3, clamp_u64);

macro_rules! clamp_float_impl {
    ($variant:ident, $get:ident, $name:ident) => {
        pub(crate) fn $name(a: &[Value], span: Option<Span>) -> Result<Value, Error> {
            let (value, low, high) = $get(a)?;
            if low.is_nan() || high.is_nan() || low > high {
                return Err(Error::runtime(ErrorKind::InvalidClampRange, span));
            }
            let clamped = if value < low {
                low
            } else if value > high {
                high
            } else {
                value
            };
            Ok(Value::$variant(clamped))
        }
    };
}

clamp_float_impl!(F64, f64_3, clamp_f64);
clamp_float_impl!(F32, f32_3, clamp_f32);

pub(crate) fn power_i64(a: &[Value], span: Option<Span>) -> Result<Value, Error> {
    let base = i64_1(a)?;
    let exponent = u32_arg(a, 1, "PowerI64 的指数")?;
    let value = base
        .checked_pow(exponent)
        .ok_or_else(|| Error::runtime(ErrorKind::IntegerOverflow, span))?;
    Ok(Value::I64(value))
}

pub(crate) fn wrapping_add_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i64_total_bin(a, i64::wrapping_add)
}
pub(crate) fn wrapping_add_i32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i32_total_bin(a, i32::wrapping_add)
}
pub(crate) fn wrapping_add_u8(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u8_total_bin(a, u8::wrapping_add)
}
pub(crate) fn wrapping_add_u32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u32_total_bin(a, u32::wrapping_add)
}
pub(crate) fn wrapping_add_u64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u64_total_bin(a, u64::wrapping_add)
}

pub(crate) fn wrapping_sub_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i64_total_bin(a, i64::wrapping_sub)
}
pub(crate) fn wrapping_sub_i32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i32_total_bin(a, i32::wrapping_sub)
}
pub(crate) fn wrapping_sub_u8(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u8_total_bin(a, u8::wrapping_sub)
}
pub(crate) fn wrapping_sub_u32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u32_total_bin(a, u32::wrapping_sub)
}
pub(crate) fn wrapping_sub_u64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u64_total_bin(a, u64::wrapping_sub)
}

pub(crate) fn wrapping_mul_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i64_total_bin(a, i64::wrapping_mul)
}
pub(crate) fn wrapping_mul_i32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i32_total_bin(a, i32::wrapping_mul)
}
pub(crate) fn wrapping_mul_u8(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u8_total_bin(a, u8::wrapping_mul)
}
pub(crate) fn wrapping_mul_u32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u32_total_bin(a, u32::wrapping_mul)
}
pub(crate) fn wrapping_mul_u64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u64_total_bin(a, u64::wrapping_mul)
}

pub(crate) fn wrapping_power_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let base = i64_1(a)?;
    let exponent = u32_arg(a, 1, "WrappingPowerI64 的指数")?;
    Ok(Value::I64(base.wrapping_pow(exponent)))
}

pub(crate) fn saturating_add_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i64_total_bin(a, i64::saturating_add)
}
pub(crate) fn saturating_add_i32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i32_total_bin(a, i32::saturating_add)
}
pub(crate) fn saturating_add_u8(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u8_total_bin(a, u8::saturating_add)
}
pub(crate) fn saturating_add_u32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u32_total_bin(a, u32::saturating_add)
}
pub(crate) fn saturating_add_u64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u64_total_bin(a, u64::saturating_add)
}

pub(crate) fn saturating_sub_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i64_total_bin(a, i64::saturating_sub)
}
pub(crate) fn saturating_sub_i32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i32_total_bin(a, i32::saturating_sub)
}
pub(crate) fn saturating_sub_u8(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u8_total_bin(a, u8::saturating_sub)
}
pub(crate) fn saturating_sub_u32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u32_total_bin(a, u32::saturating_sub)
}
pub(crate) fn saturating_sub_u64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u64_total_bin(a, u64::saturating_sub)
}

pub(crate) fn saturating_mul_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i64_total_bin(a, i64::saturating_mul)
}
pub(crate) fn saturating_mul_i32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i32_total_bin(a, i32::saturating_mul)
}
pub(crate) fn saturating_mul_u8(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u8_total_bin(a, u8::saturating_mul)
}
pub(crate) fn saturating_mul_u32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u32_total_bin(a, u32::saturating_mul)
}
pub(crate) fn saturating_mul_u64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u64_total_bin(a, u64::saturating_mul)
}

pub(crate) fn saturating_power_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let base = i64_1(a)?;
    let exponent = u32_arg(a, 1, "SaturatingPowerI64 的指数")?;
    Ok(Value::I64(base.saturating_pow(exponent)))
}

pub(crate) fn checked_add_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i64_checked_bin(a, i64::checked_add)
}
pub(crate) fn checked_add_i32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i32_checked_bin(a, i32::checked_add)
}
pub(crate) fn checked_add_u8(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u8_checked_bin(a, u8::checked_add)
}
pub(crate) fn checked_add_u32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u32_checked_bin(a, u32::checked_add)
}
pub(crate) fn checked_add_u64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u64_checked_bin(a, u64::checked_add)
}

pub(crate) fn checked_sub_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i64_checked_bin(a, i64::checked_sub)
}
pub(crate) fn checked_sub_i32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i32_checked_bin(a, i32::checked_sub)
}
pub(crate) fn checked_sub_u8(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u8_checked_bin(a, u8::checked_sub)
}
pub(crate) fn checked_sub_u32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u32_checked_bin(a, u32::checked_sub)
}
pub(crate) fn checked_sub_u64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u64_checked_bin(a, u64::checked_sub)
}

pub(crate) fn checked_mul_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i64_checked_bin(a, i64::checked_mul)
}
pub(crate) fn checked_mul_i32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    i32_checked_bin(a, i32::checked_mul)
}
pub(crate) fn checked_mul_u8(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u8_checked_bin(a, u8::checked_mul)
}
pub(crate) fn checked_mul_u32(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u32_checked_bin(a, u32::checked_mul)
}
pub(crate) fn checked_mul_u64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    u64_checked_bin(a, u64::checked_mul)
}

pub(crate) fn checked_power_i64(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let base = i64_1(a)?;
    let exponent = u32_arg(a, 1, "CheckedPowerI64 的指数")?;
    Ok(base
        .checked_pow(exponent)
        .map_or_else(option_none, |value| option_some(Value::I64(value))))
}
