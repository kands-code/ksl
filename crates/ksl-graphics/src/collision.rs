//! 圆, 矩形与三角形之间的碰撞判断.
//!
//! 全部使用闭区间边界; 接触边缘视为相交.

use ksl_base::source::Span;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::Value;

use crate::value::{Rectangle, Vector2, f32_arg, rectangle_arg, vector2_arg};

/// `CircleContainsPoint[center, radius, point]`.
pub(crate) fn circle_contains_point(
    args: &[Value],
    _span: Option<Span>,
) -> Result<Value, Error> {
    let center = vector2_arg(args, 0, "CircleContainsPoint 的圆心")?;
    let radius = f32_arg(args, 1, "CircleContainsPoint 的半径")?;
    let point = vector2_arg(args, 2, "CircleContainsPoint 的点")?;
    Ok(Value::Bool(distance_squared(center, point) <= radius * radius))
}

/// `CircleOverlapsCircle[centerA, radiusA, centerB, radiusB]`.
pub(crate) fn circle_overlaps_circle(
    args: &[Value],
    _span: Option<Span>,
) -> Result<Value, Error> {
    let center_a = vector2_arg(args, 0, "CircleOverlapsCircle 的第一个圆心")?;
    let radius_a = f32_arg(args, 1, "CircleOverlapsCircle 的第一个半径")?;
    let center_b = vector2_arg(args, 2, "CircleOverlapsCircle 的第二个圆心")?;
    let radius_b = f32_arg(args, 3, "CircleOverlapsCircle 的第二个半径")?;
    let sum = radius_a + radius_b;
    Ok(Value::Bool(distance_squared(center_a, center_b) <= sum * sum))
}

/// `CircleOverlapsRectangle[center, radius, rect]`.
pub(crate) fn circle_overlaps_rectangle(
    args: &[Value],
    _span: Option<Span>,
) -> Result<Value, Error> {
    let center = vector2_arg(args, 0, "CircleOverlapsRectangle 的圆心")?;
    let radius = f32_arg(args, 1, "CircleOverlapsRectangle 的半径")?;
    let rect = rectangle_arg(args, 2, "CircleOverlapsRectangle 的矩形")?;
    if !is_positive(rect) {
        return Ok(Value::Bool(false));
    }
    let closest = closest_point(center, rect);
    Ok(Value::Bool(
        distance_squared(center, closest) <= radius * radius,
    ))
}

/// `TriangleContainsPoint[a, b, c, point]`; 边界算包含.
pub(crate) fn triangle_contains_point(
    args: &[Value],
    _span: Option<Span>,
) -> Result<Value, Error> {
    let a = vector2_arg(args, 0, "TriangleContainsPoint 的第一个顶点")?;
    let b = vector2_arg(args, 1, "TriangleContainsPoint 的第二个顶点")?;
    let c = vector2_arg(args, 2, "TriangleContainsPoint 的第三个顶点")?;
    let point = vector2_arg(args, 3, "TriangleContainsPoint 的点")?;
    let area = cross(a, b, c);
    if !area.is_finite() || area == 0.0 {
        return Ok(Value::Bool(false));
    }
    let ab = cross(a, b, point);
    let bc = cross(b, c, point);
    let ca = cross(c, a, point);
    let has_negative = ab < 0.0 || bc < 0.0 || ca < 0.0;
    let has_positive = ab > 0.0 || bc > 0.0 || ca > 0.0;
    Ok(Value::Bool(!(has_negative && has_positive)))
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

/// 点到矩形最近点的分量.
fn closest_point(point: Vector2, rect: Rectangle) -> Vector2 {
    Vector2 {
        x: point.x.clamp(rect.x, rect.x + rect.width),
        y: point.y.clamp(rect.y, rect.y + rect.height),
    }
}

/// 两点距离平方.
fn distance_squared(left: Vector2, right: Vector2) -> f32 {
    let x = left.x - right.x;
    let y = left.y - right.y;
    x * x + y * y
}

/// 三角形边的叉积符号.
fn cross(origin: Vector2, end: Vector2, point: Vector2) -> f32 {
    (end.x - origin.x) * (point.y - origin.y) - (end.y - origin.y) * (point.x - origin.x)
}
