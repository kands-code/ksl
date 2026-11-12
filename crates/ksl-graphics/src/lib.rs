//! ksl 图形能力.
//!
//! 本层提供纯值与纯数学函数, 图形服务与 raylib 后端.
//! 窗口, 绘制, 纹理与渲染纹理经图形服务调用后端.

use ksl_base::source::Span;
use ksl_catalog::graphics::GraphicsBuiltinId;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::Value;

mod collision;
mod color;
mod effect;
mod rectangle;
mod resource;
mod value;
mod vector;

mod backend;
pub mod service;

pub use effect::{close_window, open_window};
pub use resource::{ImageHandle, RenderTextureHandle, ShaderHandle, TextureHandle};
pub use service::GraphicsService;
pub use value::{Color, Rectangle, ShaderValue, Vector2};

/// 图形纯函数实现.
pub type PureFn = fn(&[Value], Option<Span>) -> Result<Value, Error>;

/// 按编号取图形纯函数; 副作用函数返回 `None`.
#[must_use]
#[expect(clippy::too_many_lines)]
pub fn pure(id: GraphicsBuiltinId) -> Option<PureFn> {
    match id {
        GraphicsBuiltinId::Vector2X => Some(vector::vector2_x),
        GraphicsBuiltinId::Vector2Y => Some(vector::vector2_y),
        GraphicsBuiltinId::Vector2Add => Some(vector::vector2_add),
        GraphicsBuiltinId::Vector2Sub => Some(vector::vector2_sub),
        GraphicsBuiltinId::Vector2Scale => Some(vector::vector2_scale),
        GraphicsBuiltinId::Vector2Negate => Some(vector::vector2_negate),
        GraphicsBuiltinId::Vector2Dot => Some(vector::vector2_dot),
        GraphicsBuiltinId::Vector2Length => Some(vector::vector2_length),
        GraphicsBuiltinId::Vector2LengthSquared => Some(vector::vector2_length_squared),
        GraphicsBuiltinId::Vector2Distance => Some(vector::vector2_distance),
        GraphicsBuiltinId::Vector2DistanceSquared => Some(vector::vector2_distance_squared),
        GraphicsBuiltinId::Vector2Normalize => Some(vector::vector2_normalize),
        GraphicsBuiltinId::Vector2Lerp => Some(vector::vector2_lerp),
        GraphicsBuiltinId::Vector2Rotate => Some(vector::vector2_rotate),
        GraphicsBuiltinId::Vector2Min => Some(vector::vector2_min),
        GraphicsBuiltinId::Vector2Max => Some(vector::vector2_max),
        GraphicsBuiltinId::EqualVector2 => Some(vector::equal_vector2),
        GraphicsBuiltinId::RectangleX => Some(rectangle::rectangle_x),
        GraphicsBuiltinId::RectangleY => Some(rectangle::rectangle_y),
        GraphicsBuiltinId::RectangleWidth => Some(rectangle::rectangle_width),
        GraphicsBuiltinId::RectangleHeight => Some(rectangle::rectangle_height),
        GraphicsBuiltinId::RectanglePosition => Some(rectangle::rectangle_position),
        GraphicsBuiltinId::RectangleSize => Some(rectangle::rectangle_size),
        GraphicsBuiltinId::RectangleCenter => Some(rectangle::rectangle_center),
        GraphicsBuiltinId::RectangleContainsPoint => Some(rectangle::rectangle_contains_point),
        GraphicsBuiltinId::RectangleOverlaps => Some(rectangle::rectangle_overlaps),
        GraphicsBuiltinId::RectangleIntersection => Some(rectangle::rectangle_intersection),
        GraphicsBuiltinId::CircleContainsPoint => Some(collision::circle_contains_point),
        GraphicsBuiltinId::CircleOverlapsCircle => Some(collision::circle_overlaps_circle),
        GraphicsBuiltinId::CircleOverlapsRectangle => {
            Some(collision::circle_overlaps_rectangle)
        },
        GraphicsBuiltinId::TriangleContainsPoint => Some(collision::triangle_contains_point),
        GraphicsBuiltinId::ColorR => Some(color::color_r),
        GraphicsBuiltinId::ColorG => Some(color::color_g),
        GraphicsBuiltinId::ColorB => Some(color::color_b),
        GraphicsBuiltinId::ColorA => Some(color::color_a),
        GraphicsBuiltinId::ColorFromU32 => Some(color::color_from_u32),
        GraphicsBuiltinId::ColorToU32 => Some(color::color_to_u32),
        GraphicsBuiltinId::ColorFade => Some(color::color_fade),
        GraphicsBuiltinId::ColorLerp => Some(color::color_lerp),
        GraphicsBuiltinId::EqualColor => Some(color::equal_color),
        GraphicsBuiltinId::BeginFrame
        | GraphicsBuiltinId::EndFrame
        | GraphicsBuiltinId::WindowShouldClose
        | GraphicsBuiltinId::SetTargetFPS
        | GraphicsBuiltinId::DrawFPS
        | GraphicsBuiltinId::GetFrameTime
        | GraphicsBuiltinId::GetScreenWidth
        | GraphicsBuiltinId::GetScreenHeight
        | GraphicsBuiltinId::ClearBackground
        | GraphicsBuiltinId::IsKeyPressed
        | GraphicsBuiltinId::IsKeyDown
        | GraphicsBuiltinId::IsKeyReleased
        | GraphicsBuiltinId::IsKeyUp
        | GraphicsBuiltinId::IsMouseButtonPressed
        | GraphicsBuiltinId::IsMouseButtonDown
        | GraphicsBuiltinId::IsMouseButtonReleased
        | GraphicsBuiltinId::IsMouseButtonUp
        | GraphicsBuiltinId::GetMousePosition
        | GraphicsBuiltinId::GetMouseDelta
        | GraphicsBuiltinId::GetMouseWheel
        | GraphicsBuiltinId::GetCharPressed
        | GraphicsBuiltinId::GetKeyPressed
        | GraphicsBuiltinId::SetMouseCursor
        | GraphicsBuiltinId::BeginScissor
        | GraphicsBuiltinId::EndScissor
        | GraphicsBuiltinId::DrawLine
        | GraphicsBuiltinId::DrawRectangle
        | GraphicsBuiltinId::DrawRectangleLines
        | GraphicsBuiltinId::DrawRectangleRotated
        | GraphicsBuiltinId::DrawCircle
        | GraphicsBuiltinId::DrawCircleLines
        | GraphicsBuiltinId::DrawTriangle
        | GraphicsBuiltinId::DrawTriangleLines
        | GraphicsBuiltinId::DrawText
        | GraphicsBuiltinId::MeasureText
        | GraphicsBuiltinId::CaptureScreen
        | GraphicsBuiltinId::LoadImage
        | GraphicsBuiltinId::CreateImage
        | GraphicsBuiltinId::ImageWidth
        | GraphicsBuiltinId::ImageHeight
        | GraphicsBuiltinId::GetImageColor
        | GraphicsBuiltinId::SetImageColor
        | GraphicsBuiltinId::ExportImage
        | GraphicsBuiltinId::CreateTexture
        | GraphicsBuiltinId::UnloadImage
        | GraphicsBuiltinId::LoadTexture
        | GraphicsBuiltinId::UnloadTexture
        | GraphicsBuiltinId::TextureWidth
        | GraphicsBuiltinId::TextureHeight
        | GraphicsBuiltinId::DrawTexture
        | GraphicsBuiltinId::DrawTextureRegion
        | GraphicsBuiltinId::SetTextureFilter
        | GraphicsBuiltinId::SetTextureWrap
        | GraphicsBuiltinId::GenerateTextureMipmaps
        | GraphicsBuiltinId::LoadShader
        | GraphicsBuiltinId::LoadShaderFromFragment
        | GraphicsBuiltinId::UnloadShader
        | GraphicsBuiltinId::SetShaderValue
        | GraphicsBuiltinId::BeginShaderMode
        | GraphicsBuiltinId::EndShaderMode
        | GraphicsBuiltinId::LoadRenderTexture
        | GraphicsBuiltinId::UnloadRenderTexture
        | GraphicsBuiltinId::BeginRenderTexture
        | GraphicsBuiltinId::EndRenderTexture
        | GraphicsBuiltinId::DrawRenderTexture
        | GraphicsBuiltinId::SetRenderTextureFilter => None,
    }
}

/// 调用图形内置函数; 纯函数不需要图形服务.
///
/// # Errors
///
/// 纯函数出错时返回运行时错误; 副作用函数缺少服务或服务拒绝时返回运行时错误.
pub fn call(
    id: GraphicsBuiltinId,
    service: Option<&GraphicsService>,
    task: u64,
    args: &[Value],
    span: Option<Span>,
) -> Result<Value, Error> {
    if let Some(function) = pure(id) {
        return function(args, span);
    }
    effect::call(id, service, task, args, span)
}
