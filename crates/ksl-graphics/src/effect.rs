//! 图形副作用函数.
//!
//! 窗口, 帧边界与输入读取都经图形服务; 服务缺失表示当前上下文禁用图形.

use ksl_base::name::Name;
use ksl_base::source::Span;
use ksl_catalog::graphics::{
    GraphicsBuiltinId, GraphicsError, Key, MouseButton, MouseCursor, TextureFilter,
    TextureWrap, WindowOption,
};
use ksl_diagnostics::error::{ErrorKind, RuntimeError as Error};
use ksl_value::args::{list_arg, str_arg};
use ksl_value::value::{
    Value, data_value, data_value0, option_none, option_some, result_err, result_ok,
};

use crate::backend::{InputState, WindowConfig};
use crate::resource::{ImageHandle, RenderTextureHandle, ShaderHandle, TextureHandle};
use crate::service::GraphicsService;
use crate::value::ShaderValue;

/// 调用图形副作用函数.
#[expect(clippy::too_many_lines)]
pub(crate) fn call(
    id: GraphicsBuiltinId,
    service: Option<&GraphicsService>,
    task: u64,
    args: &[Value],
    span: Option<Span>,
) -> Result<Value, Error> {
    match id {
        GraphicsBuiltinId::BeginFrame => {
            require_service(service, span)?
                .begin_frame(task)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::EndFrame => {
            require_service(service, span)?
                .end_frame(task)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::WindowShouldClose => Ok(Value::Bool(
            require_service(service, span)?
                .window_should_close(task)
                .map_err(|error| failed(&error, span))?,
        )),
        GraphicsBuiltinId::SetTargetFPS => {
            let fps = i32_arg(args, 0, "SetTargetFPS")?;
            require_service(service, span)?
                .set_target_fps(task, fps)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawFPS => {
            let x = i32_arg(args, 0, "DrawFPS 的 x")?;
            let y = i32_arg(args, 1, "DrawFPS 的 y")?;
            require_service(service, span)?
                .draw_fps(task, x, y)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::GetFrameTime => Ok(Value::F32(
            require_service(service, span)?
                .frame_time(task)
                .map_err(|error| failed(&error, span))?,
        )),
        GraphicsBuiltinId::GetScreenWidth => Ok(Value::I32(
            require_service(service, span)?
                .screen_size(task)
                .map_err(|error| failed(&error, span))?
                .0,
        )),
        GraphicsBuiltinId::GetScreenHeight => Ok(Value::I32(
            require_service(service, span)?
                .screen_size(task)
                .map_err(|error| failed(&error, span))?
                .1,
        )),
        GraphicsBuiltinId::ClearBackground => {
            let color = crate::value::color_arg(args, 0, "ClearBackground")?;
            require_service(service, span)?
                .clear_background(task, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::IsKeyPressed
        | GraphicsBuiltinId::IsKeyDown
        | GraphicsBuiltinId::IsKeyReleased
        | GraphicsBuiltinId::IsKeyUp => {
            let key = key_arg(args, 0, id.name())?;
            let state = require_service(service, span)?
                .key_state(task, key)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Bool(select_key(state, id)))
        },
        GraphicsBuiltinId::IsMouseButtonPressed
        | GraphicsBuiltinId::IsMouseButtonDown
        | GraphicsBuiltinId::IsMouseButtonReleased
        | GraphicsBuiltinId::IsMouseButtonUp => {
            let button = mouse_button_arg(args, 0, id.name())?;
            let state = require_service(service, span)?
                .mouse_button_state(task, button)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Bool(select_key(state, id)))
        },
        GraphicsBuiltinId::GetMousePosition => Ok(crate::value::vector2_value(
            require_service(service, span)?
                .mouse_position(task)
                .map_err(|error| failed(&error, span))?,
        )),
        GraphicsBuiltinId::GetMouseDelta => Ok(crate::value::vector2_value(
            require_service(service, span)?
                .mouse_delta(task)
                .map_err(|error| failed(&error, span))?,
        )),
        GraphicsBuiltinId::GetMouseWheel => Ok(Value::F32(
            require_service(service, span)?
                .mouse_wheel(task)
                .map_err(|error| failed(&error, span))?,
        )),
        GraphicsBuiltinId::GetCharPressed => {
            match require_service(service, span)?
                .char_pressed(task)
                .map_err(|error| failed(&error, span))?
            {
                Some(value) => Ok(option_some(Value::Char(value))),
                None => Ok(option_none()),
            }
        },
        GraphicsBuiltinId::GetKeyPressed => {
            match require_service(service, span)?
                .key_pressed(task)
                .map_err(|error| failed(&error, span))?
            {
                Some(key) => Ok(option_some(data_value0(
                    Name::new("Key"),
                    Name::new(key.name()),
                ))),
                None => Ok(option_none()),
            }
        },
        GraphicsBuiltinId::SetMouseCursor => {
            let cursor = mouse_cursor_arg(args, 0, "SetMouseCursor")?;
            require_service(service, span)?
                .set_mouse_cursor(task, cursor)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::BeginScissor => {
            let x = i32_arg(args, 0, "BeginScissor 的 x")?;
            let y = i32_arg(args, 1, "BeginScissor 的 y")?;
            let width = i32_arg(args, 2, "BeginScissor 的宽度")?;
            let height = i32_arg(args, 3, "BeginScissor 的高度")?;
            require_service(service, span)?
                .begin_scissor(task, x, y, width, height)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::EndScissor => {
            require_service(service, span)?
                .end_scissor(task)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawLine => {
            let start = crate::value::vector2_arg(args, 0, "DrawLine 的起点")?;
            let end = crate::value::vector2_arg(args, 1, "DrawLine 的终点")?;
            let thickness = crate::value::f32_arg(args, 2, "DrawLine 的线宽")?;
            let color = crate::value::color_arg(args, 3, "DrawLine 的颜色")?;
            require_service(service, span)?
                .draw_line(task, start, end, thickness, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawRectangle => {
            let rect = crate::value::rectangle_arg(args, 0, "DrawRectangle 的矩形")?;
            let color = crate::value::color_arg(args, 1, "DrawRectangle 的颜色")?;
            require_service(service, span)?
                .draw_rectangle(task, rect, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawRectangleLines => {
            let rect = crate::value::rectangle_arg(args, 0, "DrawRectangleLines 的矩形")?;
            let thickness = crate::value::f32_arg(args, 1, "DrawRectangleLines 的线宽")?;
            let color = crate::value::color_arg(args, 2, "DrawRectangleLines 的颜色")?;
            require_service(service, span)?
                .draw_rectangle_lines(task, rect, thickness, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawRectangleRotated => {
            let rect = crate::value::rectangle_arg(args, 0, "DrawRectangleRotated 的矩形")?;
            let origin = crate::value::vector2_arg(args, 1, "DrawRectangleRotated 的旋转原点")?;
            let rotation = crate::value::f32_arg(args, 2, "DrawRectangleRotated 的旋转角")?;
            let color = crate::value::color_arg(args, 3, "DrawRectangleRotated 的颜色")?;
            require_service(service, span)?
                .draw_rectangle_rotated(task, rect, origin, rotation, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawCircle => {
            let center = crate::value::vector2_arg(args, 0, "DrawCircle 的圆心")?;
            let radius = crate::value::f32_arg(args, 1, "DrawCircle 的半径")?;
            let color = crate::value::color_arg(args, 2, "DrawCircle 的颜色")?;
            require_service(service, span)?
                .draw_circle(task, center, radius, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawCircleLines => {
            let center = crate::value::vector2_arg(args, 0, "DrawCircleLines 的圆心")?;
            let radius = crate::value::f32_arg(args, 1, "DrawCircleLines 的半径")?;
            let color = crate::value::color_arg(args, 2, "DrawCircleLines 的颜色")?;
            require_service(service, span)?
                .draw_circle_lines(task, center, radius, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawTriangle => {
            let a = crate::value::vector2_arg(args, 0, "DrawTriangle 的第一个顶点")?;
            let b = crate::value::vector2_arg(args, 1, "DrawTriangle 的第二个顶点")?;
            let c = crate::value::vector2_arg(args, 2, "DrawTriangle 的第三个顶点")?;
            let color = crate::value::color_arg(args, 3, "DrawTriangle 的颜色")?;
            require_service(service, span)?
                .draw_triangle(task, a, b, c, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawTriangleLines => {
            let a = crate::value::vector2_arg(args, 0, "DrawTriangleLines 的第一个顶点")?;
            let b = crate::value::vector2_arg(args, 1, "DrawTriangleLines 的第二个顶点")?;
            let c = crate::value::vector2_arg(args, 2, "DrawTriangleLines 的第三个顶点")?;
            let thickness = crate::value::f32_arg(args, 3, "DrawTriangleLines 的线宽")?;
            let color = crate::value::color_arg(args, 4, "DrawTriangleLines 的颜色")?;
            require_service(service, span)?
                .draw_triangle_lines(task, a, b, c, thickness, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawText => {
            let text = str_arg(args, 0, "DrawText 的文本")?;
            let x = i32_arg(args, 1, "DrawText 的 x")?;
            let y = i32_arg(args, 2, "DrawText 的 y")?;
            let size = i32_arg(args, 3, "DrawText 的字号")?;
            let color = crate::value::color_arg(args, 4, "DrawText 的颜色")?;
            require_service(service, span)?
                .draw_text(task, text, x, y, size, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::MeasureText => {
            let text = str_arg(args, 0, "MeasureText 的文本")?;
            let size = i32_arg(args, 1, "MeasureText 的字号")?;
            Ok(Value::I32(
                require_service(service, span)?
                    .measure_text(task, text, size)
                    .map_err(|error| failed(&error, span))?,
            ))
        },
        GraphicsBuiltinId::CaptureScreen => {
            match require_service(service, span)?.capture_screen(task) {
                Ok(id) => Ok(result_ok(Value::native_opaque(ImageHandle::new(id)))),
                Err(error) => Ok(result_err(graphics_error_value(error))),
            }
        },
        GraphicsBuiltinId::LoadImage => {
            let path = str_arg(args, 0, "LoadImage 的路径")?;
            match require_service(service, span)?.load_image(task, path) {
                Ok(id) => Ok(result_ok(Value::native_opaque(ImageHandle::new(id)))),
                Err(error) => Ok(result_err(graphics_error_value(error))),
            }
        },
        GraphicsBuiltinId::CreateImage => {
            let width = i32_arg(args, 0, "CreateImage 的宽度")?;
            let height = i32_arg(args, 1, "CreateImage 的高度")?;
            let color = crate::value::color_arg(args, 2, "CreateImage 的颜色")?;
            match require_service(service, span)?.create_image(task, width, height, color) {
                Ok(id) => Ok(result_ok(Value::native_opaque(ImageHandle::new(id)))),
                Err(error) => Ok(result_err(graphics_error_value(error))),
            }
        },
        GraphicsBuiltinId::ImageWidth => Ok(Value::I32(
            require_service(service, span)?
                .image_size(task, image_arg(args, 0, "ImageWidth")?.id())
                .map_err(|error| failed(&error, span))?
                .0,
        )),
        GraphicsBuiltinId::ImageHeight => Ok(Value::I32(
            require_service(service, span)?
                .image_size(task, image_arg(args, 0, "ImageHeight")?.id())
                .map_err(|error| failed(&error, span))?
                .1,
        )),
        GraphicsBuiltinId::GetImageColor => {
            let image = image_arg(args, 0, "GetImageColor")?;
            let x = i32_arg(args, 1, "GetImageColor 的 x")?;
            let y = i32_arg(args, 2, "GetImageColor 的 y")?;
            Ok(crate::value::color_value(
                require_service(service, span)?
                    .image_color(task, image.id(), x, y)
                    .map_err(|error| failed(&error, span))?,
            ))
        },
        GraphicsBuiltinId::SetImageColor => {
            let image = image_arg(args, 0, "SetImageColor")?;
            let x = i32_arg(args, 1, "SetImageColor 的 x")?;
            let y = i32_arg(args, 2, "SetImageColor 的 y")?;
            let color = crate::value::color_arg(args, 3, "SetImageColor 的颜色")?;
            require_service(service, span)?
                .set_image_color(task, image.id(), x, y, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::ExportImage => {
            let image = image_arg(args, 0, "ExportImage")?;
            let path = str_arg(args, 1, "ExportImage 的路径")?;
            match require_service(service, span)?.export_image(task, image.id(), path) {
                Ok(()) => Ok(result_ok(Value::Nil)),
                Err(error) => Ok(result_err(graphics_error_value(error))),
            }
        },
        GraphicsBuiltinId::CreateTexture => {
            let image = image_arg(args, 0, "CreateTexture")?;
            match require_service(service, span)?.create_texture(task, image.id()) {
                Ok(id) => Ok(result_ok(Value::native_opaque(TextureHandle::new(id)))),
                Err(error) => Ok(result_err(graphics_error_value(error))),
            }
        },
        GraphicsBuiltinId::UnloadImage => {
            let image = image_arg(args, 0, "UnloadImage")?;
            require_service(service, span)?
                .unload_image(task, image.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::LoadTexture => {
            let path = str_arg(args, 0, "LoadTexture 的路径")?;
            match require_service(service, span)?.load_texture(task, path) {
                Ok(id) => Ok(result_ok(Value::native_opaque(TextureHandle::new(id)))),
                Err(error) => Ok(result_err(graphics_error_value(error))),
            }
        },
        GraphicsBuiltinId::UnloadTexture => {
            let texture = texture_arg(args, 0, "UnloadTexture")?;
            require_service(service, span)?
                .unload_texture(task, texture.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::TextureWidth => Ok(Value::I32(
            require_service(service, span)?
                .texture_size(task, texture_arg(args, 0, "TextureWidth")?.id())
                .map_err(|error| failed(&error, span))?
                .0,
        )),
        GraphicsBuiltinId::TextureHeight => Ok(Value::I32(
            require_service(service, span)?
                .texture_size(task, texture_arg(args, 0, "TextureHeight")?.id())
                .map_err(|error| failed(&error, span))?
                .1,
        )),
        GraphicsBuiltinId::DrawTexture => {
            let texture = texture_arg(args, 0, "DrawTexture")?;
            let position = crate::value::vector2_arg(args, 1, "DrawTexture 的位置")?;
            let color = crate::value::color_arg(args, 2, "DrawTexture 的颜色")?;
            require_service(service, span)?
                .draw_texture(task, texture.id(), position, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawTextureRegion => {
            let texture = texture_arg(args, 0, "DrawTextureRegion")?;
            let source = crate::value::rectangle_arg(args, 1, "DrawTextureRegion 的源矩形")?;
            let dest = crate::value::rectangle_arg(args, 2, "DrawTextureRegion 的目标矩形")?;
            let origin = crate::value::vector2_arg(args, 3, "DrawTextureRegion 的旋转原点")?;
            let rotation = crate::value::f32_arg(args, 4, "DrawTextureRegion 的旋转角")?;
            let color = crate::value::color_arg(args, 5, "DrawTextureRegion 的颜色")?;
            require_service(service, span)?
                .draw_texture_region(task, texture.id(), source, dest, origin, rotation, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::SetTextureFilter => {
            let texture = texture_arg(args, 0, "SetTextureFilter")?;
            let filter = texture_filter_arg(args, 1, "SetTextureFilter")?;
            require_service(service, span)?
                .set_texture_filter(task, texture.id(), filter)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::SetTextureWrap => {
            let texture = texture_arg(args, 0, "SetTextureWrap")?;
            let wrap = texture_wrap_arg(args, 1, "SetTextureWrap")?;
            require_service(service, span)?
                .set_texture_wrap(task, texture.id(), wrap)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::GenerateTextureMipmaps => {
            let texture = texture_arg(args, 0, "GenerateTextureMipmaps")?;
            require_service(service, span)?
                .gen_texture_mipmaps(task, texture.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::LoadRenderTexture => {
            let width = i32_arg(args, 0, "LoadRenderTexture 的宽度")?;
            let height = i32_arg(args, 1, "LoadRenderTexture 的高度")?;
            match require_service(service, span)?.load_render_texture(task, width, height) {
                Ok(id) => Ok(result_ok(Value::native_opaque(RenderTextureHandle::new(id)))),
                Err(error) => Ok(result_err(graphics_error_value(error))),
            }
        },
        GraphicsBuiltinId::UnloadRenderTexture => {
            let target = render_texture_arg(args, 0, "UnloadRenderTexture")?;
            require_service(service, span)?
                .unload_render_texture(task, target.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::BeginRenderTexture => {
            let target = render_texture_arg(args, 0, "BeginRenderTexture")?;
            require_service(service, span)?
                .begin_render_texture(task, target.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::EndRenderTexture => {
            require_service(service, span)?
                .end_render_texture(task)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::DrawRenderTexture => {
            let target = render_texture_arg(args, 0, "DrawRenderTexture")?;
            let position = crate::value::vector2_arg(args, 1, "DrawRenderTexture 的位置")?;
            let color = crate::value::color_arg(args, 2, "DrawRenderTexture 的颜色")?;
            require_service(service, span)?
                .draw_render_texture(task, target.id(), position, color)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::SetRenderTextureFilter => {
            let target = render_texture_arg(args, 0, "SetRenderTextureFilter")?;
            let filter = texture_filter_arg(args, 1, "SetRenderTextureFilter")?;
            require_service(service, span)?
                .set_render_texture_filter(task, target.id(), filter)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::LoadShader => {
            let vertex = str_arg(args, 0, "LoadShader 的顶点着色器路径")?;
            let fragment = str_arg(args, 1, "LoadShader 的片段着色器路径")?;
            match require_service(service, span)?.load_shader(task, Some(vertex), fragment) {
                Ok(id) => Ok(result_ok(Value::native_opaque(ShaderHandle::new(id)))),
                Err(error) => Ok(result_err(graphics_error_value(error))),
            }
        },
        GraphicsBuiltinId::LoadShaderFromFragment => {
            let fragment = str_arg(args, 0, "LoadShaderFromFragment 的路径")?;
            match require_service(service, span)?.load_shader(task, None, fragment) {
                Ok(id) => Ok(result_ok(Value::native_opaque(ShaderHandle::new(id)))),
                Err(error) => Ok(result_err(graphics_error_value(error))),
            }
        },
        GraphicsBuiltinId::UnloadShader => {
            let shader = shader_arg(args, 0, "UnloadShader")?;
            require_service(service, span)?
                .unload_shader(task, shader.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::SetShaderValue => {
            let shader = shader_arg(args, 0, "SetShaderValue")?;
            let name = str_arg(args, 1, "SetShaderValue 的 uniform 名")?;
            let value = shader_value_arg(args, 2, "SetShaderValue")?;
            require_service(service, span)?
                .set_shader_value(task, shader.id(), name, value)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::BeginShaderMode => {
            let shader = shader_arg(args, 0, "BeginShaderMode")?;
            require_service(service, span)?
                .begin_shader_mode(task, shader.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        GraphicsBuiltinId::EndShaderMode => {
            require_service(service, span)?
                .end_shader_mode(task)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        _ => Err(Error::internal(format!("{} 不是图形副作用函数", id.name()))),
    }
}

/// 打开窗口; 供 `@Window` 降级后的同步原语调用.
///
/// # Errors
///
/// 图形服务缺失, 参数形态不符或后端拒绝创建时返回错误.
pub fn open_window(
    service: Option<&GraphicsService>,
    task: u64,
    args: &[Value],
    span: Option<Span>,
) -> Result<Value, Error> {
    let width = i32_arg(args, 0, "@Window 的宽度")?;
    let height = i32_arg(args, 1, "@Window 的高度")?;
    let title = str_arg(args, 2, "@Window 的标题")?.to_string();
    let options = window_options(args, 3)?;
    let config = WindowConfig {
        width,
        height,
        title,
        options,
    };
    match require_service(service, span)?.open_window(task, &config) {
        Ok(()) => Ok(result_ok(Value::Nil)),
        Err(error) => Ok(result_err(graphics_error_value(error))),
    }
}

/// 关闭窗口; 供 `@Window` 降级后的同步原语调用.
///
/// # Errors
///
/// 图形服务缺失或窗口不属于当前任务时返回错误.
pub fn close_window(
    service: Option<&GraphicsService>,
    task: u64,
    span: Option<Span>,
) -> Result<Value, Error> {
    require_service(service, span)?
        .close_window(task)
        .map_err(|error| failed(&error, span))?;
    Ok(Value::Nil)
}

fn require_service(
    service: Option<&GraphicsService>,
    span: Option<Span>,
) -> Result<&GraphicsService, Error> {
    service.ok_or_else(|| {
        Error::runtime(
            ErrorKind::GraphicsFailed {
                message: "当前上下文禁用图形服务".to_string(),
            },
            span,
        )
    })
}

fn failed(error: &GraphicsError, span: Option<Span>) -> Error {
    Error::runtime(
        ErrorKind::GraphicsFailed {
            message: error.to_string(),
        },
        span,
    )
}

fn select_key(state: InputState, id: GraphicsBuiltinId) -> bool {
    match id {
        GraphicsBuiltinId::IsKeyPressed | GraphicsBuiltinId::IsMouseButtonPressed => {
            state.pressed
        },
        GraphicsBuiltinId::IsKeyDown | GraphicsBuiltinId::IsMouseButtonDown => state.down,
        GraphicsBuiltinId::IsKeyReleased | GraphicsBuiltinId::IsMouseButtonReleased => {
            state.released
        },
        GraphicsBuiltinId::IsKeyUp | GraphicsBuiltinId::IsMouseButtonUp => state.up,
        _ => false,
    }
}

fn window_options(args: &[Value], index: usize) -> Result<Vec<WindowOption>, Error> {
    let list = list_arg(args, index, "@Window 的选项")?;
    let mut options = Vec::new();
    for value in list.to_values() {
        let Value::Data(data) = value else {
            return Err(Error::internal("@Window 的选项不是 WindowOption"));
        };
        if data.ty.as_str() != "WindowOption" {
            return Err(Error::internal("@Window 的选项不是 WindowOption"));
        }
        let option = WindowOption::from_name(data.variant.as_str())
            .ok_or_else(|| Error::internal("未知的 WindowOption 变体"))?;
        options.push(option);
    }
    Ok(options)
}

fn key_arg(args: &[Value], index: usize, what: &str) -> Result<Key, Error> {
    let Value::Data(data) = args
        .get(index)
        .ok_or_else(|| Error::internal(format!("{what} 缺少按键实参")))?
    else {
        return Err(Error::internal(format!("{what} 的按键不是 Key")));
    };
    if data.ty.as_str() != "Key" {
        return Err(Error::internal(format!("{what} 的按键不是 Key")));
    }
    Key::from_name(data.variant.as_str())
        .ok_or_else(|| Error::internal(format!("{what} 的按键变体未知")))
}

fn mouse_cursor_arg(args: &[Value], index: usize, what: &str) -> Result<MouseCursor, Error> {
    let Value::Data(data) = args
        .get(index)
        .ok_or_else(|| Error::internal(format!("{what} 缺少鼠标光标实参")))?
    else {
        return Err(Error::internal(format!("{what} 的鼠标光标不是 MouseCursor")));
    };
    if data.ty.as_str() != "MouseCursor" {
        return Err(Error::internal(format!("{what} 的鼠标光标不是 MouseCursor")));
    }
    MouseCursor::from_name(data.variant.as_str())
        .ok_or_else(|| Error::internal(format!("{what} 的鼠标光标变体未知")))
}

fn mouse_button_arg(args: &[Value], index: usize, what: &str) -> Result<MouseButton, Error> {
    let Value::Data(data) = args
        .get(index)
        .ok_or_else(|| Error::internal(format!("{what} 缺少鼠标按钮实参")))?
    else {
        return Err(Error::internal(format!("{what} 的鼠标按钮不是 MouseButton")));
    };
    if data.ty.as_str() != "MouseButton" {
        return Err(Error::internal(format!("{what} 的鼠标按钮不是 MouseButton")));
    }
    MouseButton::from_name(data.variant.as_str())
        .ok_or_else(|| Error::internal(format!("{what} 的鼠标按钮变体未知")))
}

fn image_arg(args: &[Value], index: usize, what: &str) -> Result<ImageHandle, Error> {
    args.get(index)
        .and_then(Value::as_opaque::<ImageHandle>)
        .copied()
        .ok_or_else(|| Error::internal(format!("{what} 的图像句柄无效")))
}

fn texture_arg(args: &[Value], index: usize, what: &str) -> Result<TextureHandle, Error> {
    args.get(index)
        .and_then(Value::as_opaque::<TextureHandle>)
        .copied()
        .ok_or_else(|| Error::internal(format!("{what} 的纹理句柄无效")))
}

fn shader_arg(args: &[Value], index: usize, what: &str) -> Result<ShaderHandle, Error> {
    args.get(index)
        .and_then(Value::as_opaque::<ShaderHandle>)
        .copied()
        .ok_or_else(|| Error::internal(format!("{what} 的着色器句柄无效")))
}

fn shader_value_arg(args: &[Value], index: usize, what: &str) -> Result<ShaderValue, Error> {
    let Value::Data(data) = args
        .get(index)
        .ok_or_else(|| Error::internal(format!("{what} 缺少 uniform 值")))?
    else {
        return Err(Error::internal(format!("{what} 的 uniform 值不是 ShaderValue")));
    };
    if data.ty.as_str() != "ShaderValue" {
        return Err(Error::internal(format!("{what} 的 uniform 值不是 ShaderValue")));
    }
    let fields = &data.fields;
    match data.variant.as_str() {
        "Float" => match fields.first() {
            Some(Value::F32(value)) => Ok(ShaderValue::Float(*value)),
            _ => Err(Error::internal(format!("{what} 的 Float 字段形态不符"))),
        },
        "Vec2" => {
            let (Some(Value::F32(x)), Some(Value::F32(y))) = (fields.first(), fields.get(1))
            else {
                return Err(Error::internal(format!("{what} 的 Vec2 字段形态不符")));
            };
            Ok(ShaderValue::Vec2(*x, *y))
        },
        "Vec3" => {
            let (Some(Value::F32(x)), Some(Value::F32(y)), Some(Value::F32(z))) =
                (fields.first(), fields.get(1), fields.get(2))
            else {
                return Err(Error::internal(format!("{what} 的 Vec3 字段形态不符")));
            };
            Ok(ShaderValue::Vec3(*x, *y, *z))
        },
        "Vec4" => {
            let (
                Some(Value::F32(x)),
                Some(Value::F32(y)),
                Some(Value::F32(z)),
                Some(Value::F32(w)),
            ) = (fields.first(), fields.get(1), fields.get(2), fields.get(3))
            else {
                return Err(Error::internal(format!("{what} 的 Vec4 字段形态不符")));
            };
            Ok(ShaderValue::Vec4(*x, *y, *z, *w))
        },
        "Int" => match fields.first() {
            Some(Value::I32(value)) => Ok(ShaderValue::Int(*value)),
            _ => Err(Error::internal(format!("{what} 的 Int 字段形态不符"))),
        },
        "Texture" => {
            let Some(texture) = fields.first().and_then(Value::as_opaque::<TextureHandle>)
            else {
                return Err(Error::internal(format!("{what} 的 Texture 字段形态不符")));
            };
            Ok(ShaderValue::Texture(texture.id()))
        },
        _ => Err(Error::internal(format!("{what} 的 ShaderValue 变体未知"))),
    }
}

fn render_texture_arg(
    args: &[Value],
    index: usize,
    what: &str,
) -> Result<RenderTextureHandle, Error> {
    args.get(index)
        .and_then(Value::as_opaque::<RenderTextureHandle>)
        .copied()
        .ok_or_else(|| Error::internal(format!("{what} 的渲染纹理句柄无效")))
}

fn texture_filter_arg(
    args: &[Value],
    index: usize,
    what: &str,
) -> Result<TextureFilter, Error> {
    let Value::Data(data) = args
        .get(index)
        .ok_or_else(|| Error::internal(format!("{what} 缺少过滤模式实参")))?
    else {
        return Err(Error::internal(format!("{what} 的过滤模式不是 TextureFilter")));
    };
    if data.ty.as_str() != "TextureFilter" {
        return Err(Error::internal(format!("{what} 的过滤模式不是 TextureFilter")));
    }
    TextureFilter::from_name(data.variant.as_str())
        .ok_or_else(|| Error::internal(format!("{what} 的过滤模式变体未知")))
}

fn texture_wrap_arg(args: &[Value], index: usize, what: &str) -> Result<TextureWrap, Error> {
    let Value::Data(data) = args
        .get(index)
        .ok_or_else(|| Error::internal(format!("{what} 缺少环绕模式实参")))?
    else {
        return Err(Error::internal(format!("{what} 的环绕模式不是 TextureWrap")));
    };
    if data.ty.as_str() != "TextureWrap" {
        return Err(Error::internal(format!("{what} 的环绕模式不是 TextureWrap")));
    }
    TextureWrap::from_name(data.variant.as_str())
        .ok_or_else(|| Error::internal(format!("{what} 的环绕模式变体未知")))
}

fn i32_arg(args: &[Value], index: usize, what: &str) -> Result<i32, Error> {
    match args.get(index) {
        Some(Value::I32(value)) => Ok(*value),
        _ => Err(Error::internal(format!("{what} 不是 i32"))),
    }
}

fn graphics_error_value(error: GraphicsError) -> Value {
    let ty = Name::new("GraphicsError");
    match error {
        GraphicsError::UnsupportedOption(option) => data_value(
            ty,
            Name::new("UnsupportedOption"),
            [Value::string(option.name())],
        ),
        GraphicsError::Backend(message) => {
            data_value(ty, Name::new("Backend"), [Value::string(&message)])
        },
        GraphicsError::InvalidUniform(name) => {
            data_value(ty, Name::new("InvalidUniform"), [Value::string(&name)])
        },
        other => data_value0(ty, Name::new(other.name())),
    }
}
