//! 二维向量运算.

use ksl_base::source::Span;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::Value;

use crate::value::{Vector2, f32_arg, vector2_arg, vector2_value};

/// `Vector2X[v]`.
pub(crate) fn vector2_x(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::F32(vector2_arg(args, 0, "Vector2X")?.x))
}

/// `Vector2Y[v]`.
pub(crate) fn vector2_y(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::F32(vector2_arg(args, 0, "Vector2Y")?.y))
}

/// `Vector2Add[a, b]`.
pub(crate) fn vector2_add(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = vector2_arg(args, 0, "Vector2Add 的左操作数")?;
    let right = vector2_arg(args, 1, "Vector2Add 的右操作数")?;
    Ok(vector2_value(Vector2 {
        x: left.x + right.x,
        y: left.y + right.y,
    }))
}

/// `Vector2Sub[a, b]`.
pub(crate) fn vector2_sub(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = vector2_arg(args, 0, "Vector2Sub 的左操作数")?;
    let right = vector2_arg(args, 1, "Vector2Sub 的右操作数")?;
    Ok(vector2_value(Vector2 {
        x: left.x - right.x,
        y: left.y - right.y,
    }))
}

/// `Vector2Scale[v, factor]`.
pub(crate) fn vector2_scale(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let value = vector2_arg(args, 0, "Vector2Scale 的向量")?;
    let factor = f32_arg(args, 1, "Vector2Scale 的系数")?;
    Ok(vector2_value(Vector2 {
        x: value.x * factor,
        y: value.y * factor,
    }))
}

/// `Vector2Negate[v]`.
pub(crate) fn vector2_negate(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let value = vector2_arg(args, 0, "Vector2Negate")?;
    Ok(vector2_value(Vector2 {
        x: -value.x,
        y: -value.y,
    }))
}

/// `Vector2Dot[a, b]`.
pub(crate) fn vector2_dot(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = vector2_arg(args, 0, "Vector2Dot 的左操作数")?;
    let right = vector2_arg(args, 1, "Vector2Dot 的右操作数")?;
    Ok(Value::F32(left.x * right.x + left.y * right.y))
}

/// `Vector2Length[v]`.
pub(crate) fn vector2_length(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let value = vector2_arg(args, 0, "Vector2Length")?;
    Ok(Value::F32(value.x.hypot(value.y)))
}

/// `Vector2LengthSquared[v]`.
pub(crate) fn vector2_length_squared(
    args: &[Value],
    _span: Option<Span>,
) -> Result<Value, Error> {
    let value = vector2_arg(args, 0, "Vector2LengthSquared")?;
    Ok(Value::F32(value.x * value.x + value.y * value.y))
}

/// `Vector2Distance[a, b]`.
pub(crate) fn vector2_distance(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = vector2_arg(args, 0, "Vector2Distance 的左操作数")?;
    let right = vector2_arg(args, 1, "Vector2Distance 的右操作数")?;
    Ok(Value::F32((left.x - right.x).hypot(left.y - right.y)))
}

/// `Vector2DistanceSquared[a, b]`.
pub(crate) fn vector2_distance_squared(
    args: &[Value],
    _span: Option<Span>,
) -> Result<Value, Error> {
    let left = vector2_arg(args, 0, "Vector2DistanceSquared 的左操作数")?;
    let right = vector2_arg(args, 1, "Vector2DistanceSquared 的右操作数")?;
    let x = left.x - right.x;
    let y = left.y - right.y;
    Ok(Value::F32(x * x + y * y))
}

/// `Vector2Normalize[v]`; 零向量返回零向量.
pub(crate) fn vector2_normalize(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let value = vector2_arg(args, 0, "Vector2Normalize")?;
    let length = value.x.hypot(value.y);
    if length == 0.0 {
        return Ok(vector2_value(Vector2 { x: 0.0, y: 0.0 }));
    }
    Ok(vector2_value(Vector2 {
        x: value.x / length,
        y: value.y / length,
    }))
}

/// `Vector2Lerp[a, b, t]`.
pub(crate) fn vector2_lerp(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = vector2_arg(args, 0, "Vector2Lerp 的起点")?;
    let right = vector2_arg(args, 1, "Vector2Lerp 的终点")?;
    let t = f32_arg(args, 2, "Vector2Lerp 的比例")?;
    Ok(vector2_value(Vector2 {
        x: left.x + (right.x - left.x) * t,
        y: left.y + (right.y - left.y) * t,
    }))
}

/// `Vector2Rotate[v, radians]`; 坐标系 y 向下.
pub(crate) fn vector2_rotate(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let value = vector2_arg(args, 0, "Vector2Rotate 的向量")?;
    let angle = f32_arg(args, 1, "Vector2Rotate 的角度")?;
    let (sin, cos) = angle.sin_cos();
    Ok(vector2_value(Vector2 {
        x: value.x * cos - value.y * sin,
        y: value.x * sin + value.y * cos,
    }))
}

/// `Vector2Min[a, b]`.
pub(crate) fn vector2_min(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = vector2_arg(args, 0, "Vector2Min 的左操作数")?;
    let right = vector2_arg(args, 1, "Vector2Min 的右操作数")?;
    Ok(vector2_value(Vector2 {
        x: left.x.min(right.x),
        y: left.y.min(right.y),
    }))
}

/// `Vector2Max[a, b]`.
pub(crate) fn vector2_max(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = vector2_arg(args, 0, "Vector2Max 的左操作数")?;
    let right = vector2_arg(args, 1, "Vector2Max 的右操作数")?;
    Ok(vector2_value(Vector2 {
        x: left.x.max(right.x),
        y: left.y.max(right.y),
    }))
}

/// `EqualVector2[a, b]`.
#[expect(clippy::float_cmp)]
pub(crate) fn equal_vector2(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = vector2_arg(args, 0, "EqualVector2 的左操作数")?;
    let right = vector2_arg(args, 1, "EqualVector2 的右操作数")?;
    Ok(Value::Bool(left.x == right.x && left.y == right.y))
}
