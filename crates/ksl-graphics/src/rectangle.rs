//! 矩形投影与相交判断.

use ksl_base::source::Span;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::{Value, option_none, option_some};

use crate::value::{
    Rectangle, Vector2, rectangle_arg, rectangle_value, vector2_arg, vector2_value,
};

/// `RectangleX[r]`.
pub(crate) fn rectangle_x(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::F32(rectangle_arg(args, 0, "RectangleX")?.x))
}

/// `RectangleY[r]`.
pub(crate) fn rectangle_y(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::F32(rectangle_arg(args, 0, "RectangleY")?.y))
}

/// `RectangleWidth[r]`.
pub(crate) fn rectangle_width(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::F32(rectangle_arg(args, 0, "RectangleWidth")?.width))
}

/// `RectangleHeight[r]`.
pub(crate) fn rectangle_height(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    Ok(Value::F32(rectangle_arg(args, 0, "RectangleHeight")?.height))
}

/// `RectanglePosition[r]`.
pub(crate) fn rectangle_position(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let value = rectangle_arg(args, 0, "RectanglePosition")?;
    Ok(vector2_value(Vector2 {
        x: value.x,
        y: value.y,
    }))
}

/// `RectangleSize[r]`.
pub(crate) fn rectangle_size(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let value = rectangle_arg(args, 0, "RectangleSize")?;
    Ok(vector2_value(Vector2 {
        x: value.width,
        y: value.height,
    }))
}

/// `RectangleCenter[r]`.
pub(crate) fn rectangle_center(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let value = rectangle_arg(args, 0, "RectangleCenter")?;
    Ok(vector2_value(Vector2 {
        x: value.x + value.width / 2.0,
        y: value.y + value.height / 2.0,
    }))
}

/// `RectangleContainsPoint[r, point]`; 左上与右下边界都算包含.
pub(crate) fn rectangle_contains_point(
    args: &[Value],
    _span: Option<Span>,
) -> Result<Value, Error> {
    let rect = rectangle_arg(args, 0, "RectangleContainsPoint 的矩形")?;
    let point = vector2_arg(args, 1, "RectangleContainsPoint 的点")?;
    if !is_positive(rect) {
        return Ok(Value::Bool(false));
    }
    let inside = point.x >= rect.x
        && point.x <= rect.x + rect.width
        && point.y >= rect.y
        && point.y <= rect.y + rect.height;
    Ok(Value::Bool(inside))
}

/// `RectangleOverlaps[a, b]`; 只有正面积交集才算重叠.
pub(crate) fn rectangle_overlaps(args: &[Value], _span: Option<Span>) -> Result<Value, Error> {
    let left = rectangle_arg(args, 0, "RectangleOverlaps 的左操作数")?;
    let right = rectangle_arg(args, 1, "RectangleOverlaps 的右操作数")?;
    Ok(Value::Bool(overlaps(left, right)))
}

/// `RectangleIntersection[a, b]`; 无正面积交集时返回 None.
pub(crate) fn rectangle_intersection(
    args: &[Value],
    _span: Option<Span>,
) -> Result<Value, Error> {
    let left = rectangle_arg(args, 0, "RectangleIntersection 的左操作数")?;
    let right = rectangle_arg(args, 1, "RectangleIntersection 的右操作数")?;
    if !overlaps(left, right) {
        return Ok(option_none());
    }
    let x = left.x.max(right.x);
    let y = left.y.max(right.y);
    let right_edge = (left.x + left.width).min(right.x + right.width);
    let bottom_edge = (left.y + left.height).min(right.y + right.height);
    Ok(option_some(rectangle_value(Rectangle {
        x,
        y,
        width: right_edge - x,
        height: bottom_edge - y,
    })))
}

/// 正面积交集判定.
fn overlaps(left: Rectangle, right: Rectangle) -> bool {
    if !is_positive(left) || !is_positive(right) {
        return false;
    }
    left.x < right.x + right.width
        && right.x < left.x + left.width
        && left.y < right.y + right.height
        && right.y < left.y + left.height
}

/// 矩形是否具有有限正面积.
fn is_positive(rect: Rectangle) -> bool {
    rect.x.is_finite()
        && rect.y.is_finite()
        && rect.width.is_finite()
        && rect.height.is_finite()
        && rect.width > 0.0
        && rect.height > 0.0
}
