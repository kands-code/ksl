//! RGBA 颜色通道访问, 打包与混合.
//!
//! 颜色为 8 位直通 alpha; 整数打包顺序为 0xRRGGBBAA.

use ksl_base::source::Span;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::args::u32_arg;
use ksl_value::value::Value;

use crate::value::{Color, color_arg, color_value, f32_arg};

/// `ColorR[c]`.
pub(crate) fn color_r(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::U8(color_arg(args, 0, "ColorR")?.r))
}

/// `ColorG[c]`.
pub(crate) fn color_g(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::U8(color_arg(args, 0, "ColorG")?.g))
}

/// `ColorB[c]`.
pub(crate) fn color_b(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::U8(color_arg(args, 0, "ColorB")?.b))
}

/// `ColorA[c]`.
pub(crate) fn color_a(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::U8(color_arg(args, 0, "ColorA")?.a))
}

/// `ColorFromU32[0xRRGGBBAA]`.
pub(crate) fn color_from_u32(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let packed = u32_arg(args, 0, "ColorFromU32")?;
    let [r, g, b, a] = packed.to_be_bytes();
    Ok(color_value(Color { r, g, b, a }))
}

/// `ColorToU32[c]`.
pub(crate) fn color_to_u32(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let color = color_arg(args, 0, "ColorToU32")?;
    Ok(Value::U32(
        (u32::from(color.r) << 24)
            | (u32::from(color.g) << 16)
            | (u32::from(color.b) << 8)
            | u32::from(color.a),
    ))
}

/// `ColorFade[c, factor]`; 只缩放 alpha.
pub(crate) fn color_fade(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let color = color_arg(args, 0, "ColorFade 的颜色")?;
    let factor = f32_arg(args, 1, "ColorFade 的系数")?;
    Ok(color_value(Color {
        a: round_channel(f32::from(color.a) * factor),
        ..color
    }))
}

/// `ColorLerp[a, b, t]`.
pub(crate) fn color_lerp(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = color_arg(args, 0, "ColorLerp 的起点")?;
    let right = color_arg(args, 1, "ColorLerp 的终点")?;
    let t = f32_arg(args, 2, "ColorLerp 的比例")?;
    Ok(color_value(Color {
        r: lerp_channel(left.r, right.r, t),
        g: lerp_channel(left.g, right.g, t),
        b: lerp_channel(left.b, right.b, t),
        a: lerp_channel(left.a, right.a, t),
    }))
}

/// `EqualColor[a, b]`.
pub(crate) fn equal_color(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = color_arg(args, 0, "EqualColor 的左操作数")?;
    let right = color_arg(args, 1, "EqualColor 的右操作数")?;
    Ok(Value::Bool(
        left.r == right.r && left.g == right.g && left.b == right.b && left.a == right.a,
    ))
}

/// 线性插值单个通道.
fn lerp_channel(left: u8, right: u8, t: f32) -> u8 {
    round_channel(f32::from(left) + (f32::from(right) - f32::from(left)) * t)
}

/// 四舍五入并截断到 0 至 255.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn round_channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}
