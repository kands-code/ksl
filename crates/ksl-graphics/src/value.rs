//! 图形值的实参提取与构造.
//!
//! 实参形态由检查器担保; 失败都表示实现与检查器不一致.

use ksl_base::name::Name;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::{Value, data_value};

/// 向量分量.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}

/// 矩形分量.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rectangle {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// RGBA 颜色.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// 着色器 uniform 值.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShaderValue {
    /// 单浮点.
    Float(f32),
    /// 二维向量.
    Vec2(f32, f32),
    /// 三维向量.
    Vec3(f32, f32, f32),
    /// 四维向量.
    Vec4(f32, f32, f32, f32),
    /// 单整数.
    Int(i32),
    /// 纹理编号.
    Texture(u64),
}

/// 取 f32 实参.
pub(crate) fn f32_arg(args: &[Value], index: usize, what: &str) -> Result<f32, Error> {
    match args.get(index) {
        Some(Value::F32(value)) => Ok(*value),
        _ => Err(Error::internal(format!("{what} 的实参不是 f32"))),
    }
}

/// 取图形 Data 的字段.
fn data_fields<'a>(
    args: &'a [Value],
    index: usize,
    ty: &str,
    variant: &str,
    what: &str,
) -> Result<&'a [Value], Error> {
    match args.get(index) {
        Some(Value::Data(data))
            if data.ty.as_str() == ty && data.variant.as_str() == variant =>
        {
            Ok(&data.fields)
        },
        _ => Err(Error::internal(format!("{what} 的实参不是 {ty}"))),
    }
}

/// 取向量实参.
pub(crate) fn vector2_arg(args: &[Value], index: usize, what: &str) -> Result<Vector2, Error> {
    let fields = data_fields(args, index, "Vector2", "Vec2", what)?;
    let (Some(Value::F32(x)), Some(Value::F32(y))) = (fields.first(), fields.get(1)) else {
        return Err(Error::internal(format!("{what} 的向量字段形态不符")));
    };
    Ok(Vector2 { x: *x, y: *y })
}

/// 取矩形实参.
pub(crate) fn rectangle_arg(
    args: &[Value],
    index: usize,
    what: &str,
) -> Result<Rectangle, Error> {
    let fields = data_fields(args, index, "Rectangle", "Rect", what)?;
    let (
        Some(Value::F32(x)),
        Some(Value::F32(y)),
        Some(Value::F32(width)),
        Some(Value::F32(height)),
    ) = (fields.first(), fields.get(1), fields.get(2), fields.get(3))
    else {
        return Err(Error::internal(format!("{what} 的矩形字段形态不符")));
    };
    Ok(Rectangle {
        x: *x,
        y: *y,
        width: *width,
        height: *height,
    })
}

/// 取颜色实参.
pub(crate) fn color_arg(args: &[Value], index: usize, what: &str) -> Result<Color, Error> {
    let fields = data_fields(args, index, "Color", "Rgba", what)?;
    let (Some(Value::U8(r)), Some(Value::U8(g)), Some(Value::U8(b)), Some(Value::U8(a))) =
        (fields.first(), fields.get(1), fields.get(2), fields.get(3))
    else {
        return Err(Error::internal(format!("{what} 的颜色字段形态不符")));
    };
    Ok(Color {
        r: *r,
        g: *g,
        b: *b,
        a: *a,
    })
}

/// 构造向量值.
pub(crate) fn vector2_value(value: Vector2) -> Value {
    data_value(
        Name::new("Vector2"),
        Name::new("Vec2"),
        [Value::F32(value.x), Value::F32(value.y)],
    )
}

/// 构造矩形值.
pub(crate) fn rectangle_value(value: Rectangle) -> Value {
    data_value(
        Name::new("Rectangle"),
        Name::new("Rect"),
        vec![
            Value::F32(value.x),
            Value::F32(value.y),
            Value::F32(value.width),
            Value::F32(value.height),
        ],
    )
}

/// 构造颜色值.
pub(crate) fn color_value(value: Color) -> Value {
    data_value(
        Name::new("Color"),
        Name::new("Rgba"),
        vec![
            Value::U8(value.r),
            Value::U8(value.g),
            Value::U8(value.b),
            Value::U8(value.a),
        ],
    )
}
