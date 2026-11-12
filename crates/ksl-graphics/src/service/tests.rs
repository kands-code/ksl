//! 图形服务的窗口归属, 帧边界与后端命令.

use ksl_catalog::graphics::{
    GraphicsError, Key, MouseCursor, TextureFilter, TextureWrap, WindowOption,
};

use super::GraphicsService;
use crate::backend::recording::RecordingBackend;
use crate::backend::{FrameCommand, WindowConfig};
use crate::value::{Color, ShaderValue, Vector2};

fn config() -> WindowConfig {
    WindowConfig {
        width: 320,
        height: 200,
        title: "test".to_string(),
        options: vec![WindowOption::Resizable],
    }
}

fn color(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

#[test]
fn window_is_owned_by_opening_task() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    service.open_window(1, &config()).expect("窗口应可创建");
    assert!(matches!(
        service.key_state(2, Key::A),
        Err(GraphicsError::WrongTask)
    ));
    assert!(matches!(service.begin_frame(2), Err(GraphicsError::WrongTask)));
    service.close_window(1).expect("所有者应可关闭窗口");
    assert!(matches!(
        service.begin_frame(1),
        Err(GraphicsError::NotInitialized)
    ));
}

#[test]
fn frame_records_clear_and_counts_once() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    let white = color(255, 255, 255, 255);
    service.open_window(7, &config()).expect("窗口应可创建");
    service.begin_frame(7).expect("应可开始帧");
    service.clear_background(7, white).expect("应可清屏");
    service.end_frame(7).expect("应可结束帧");
    assert_eq!(recorder.commands(), vec![FrameCommand::Clear(white)]);
    assert_eq!(recorder.frame_count(), 1);
}

#[test]
fn drawing_primitives_are_recorded() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    let white = color(255, 255, 255, 255);
    service.open_window(1, &config()).expect("窗口应可创建");
    service.begin_frame(1).expect("应可开始帧");
    service
        .draw_line(
            1,
            Vector2 { x: 0.0, y: 0.0 },
            Vector2 { x: 4.0, y: 4.0 },
            1.0,
            white,
        )
        .expect("应可画线");
    service
        .draw_text(1, "ksl", 0, 0, 16, white)
        .expect("应可绘制文本");
    service.end_frame(1).expect("应可结束帧");
    let commands = recorder.commands();
    assert!(matches!(commands[0], FrameCommand::Line { .. }));
    assert!(matches!(commands[1], FrameCommand::Text { .. }));
    assert_eq!(commands.len(), 2);
}

#[test]
fn texture_draw_maps_to_region() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    let white = color(255, 255, 255, 255);
    service.open_window(1, &config()).expect("窗口应可创建");
    let texture = service.load_texture(1, "dummy.png").expect("应可加载纹理");
    service
        .set_texture_filter(1, texture, TextureFilter::Point)
        .expect("应可设置过滤");
    service.begin_frame(1).expect("应可开始帧");
    service
        .draw_texture(1, texture, Vector2 { x: 0.0, y: 0.0 }, white)
        .expect("应可绘制纹理");
    service.end_frame(1).expect("应可结束帧");
    let commands = recorder.commands();
    assert!(matches!(commands[0], FrameCommand::DrawTextureRegion { .. }));
    assert_eq!(commands.len(), 1);
}

#[test]
fn render_texture_capture_is_recorded() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    let white = color(255, 255, 255, 255);
    service.open_window(1, &config()).expect("窗口应可创建");
    let target = service
        .load_render_texture(1, 64, 32)
        .expect("应可创建渲染纹理");
    service.begin_frame(1).expect("应可开始帧");
    service
        .begin_render_texture(1, target)
        .expect("应可进入渲染纹理");
    service.clear_background(1, white).expect("应可清屏渲染纹理");
    service.end_render_texture(1).expect("应可退出渲染纹理");
    service
        .draw_render_texture(1, target, Vector2 { x: 0.0, y: 0.0 }, white)
        .expect("应可绘制渲染纹理");
    service.end_frame(1).expect("应可结束帧");
    let commands = recorder.commands();
    assert!(matches!(commands[0], FrameCommand::BeginRenderTexture { .. }));
    assert!(matches!(commands[1], FrameCommand::Clear(_)));
    assert!(matches!(commands[2], FrameCommand::EndRenderTexture));
    assert!(matches!(commands[3], FrameCommand::DrawRenderTexture { .. }));
    assert_eq!(commands.len(), 4);
}

#[test]
fn image_pixels_can_be_read_and_written() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    let red = color(255, 0, 0, 255);
    let blue = color(0, 0, 255, 255);
    service.open_window(1, &config()).expect("窗口应可创建");
    let image = service.create_image(1, 2, 2, red).expect("应可创建图像");
    assert_eq!(service.image_size(1, image), Ok((2, 2)));
    assert_eq!(service.image_color(1, image, 0, 1), Ok(red));
    service
        .set_image_color(1, image, 1, 1, blue)
        .expect("应可写入像素");
    assert_eq!(service.image_color(1, image, 1, 1), Ok(blue));
    assert_eq!(
        service.image_color(1, image, 2, 0),
        Err(GraphicsError::PixelOutOfBounds)
    );
}

#[test]
fn texture_metadata_and_drawing_are_recorded() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    let red = color(255, 0, 0, 255);
    service.open_window(1, &config()).expect("窗口应可创建");
    let image = service.create_image(1, 2, 2, red).expect("应可创建图像");
    let texture = service.create_texture(1, image).expect("应可从图像创建纹理");
    assert_eq!(service.texture_size(1, texture), Ok((2, 2)));
    service.begin_frame(1).expect("应可开始帧");
    service
        .set_texture_wrap(1, texture, TextureWrap::MirrorRepeat)
        .expect("应可设置环绕");
    service
        .gen_texture_mipmaps(1, texture)
        .expect("应可生成 mipmap");
    service
        .draw_texture_region(
            1,
            texture,
            crate::Rectangle {
                x: 0.0,
                y: 0.0,
                width: 2.0,
                height: 2.0,
            },
            crate::Rectangle {
                x: 10.0,
                y: 10.0,
                width: 4.0,
                height: 4.0,
            },
            Vector2 { x: 0.0, y: 0.0 },
            0.0,
            red,
        )
        .expect("应可绘制纹理区域");
    service.end_frame(1).expect("应可结束帧");
    let commands = recorder.commands();
    assert!(matches!(commands[0], FrameCommand::SetTextureWrap { .. }));
    assert!(matches!(
        commands[1],
        FrameCommand::GenerateTextureMipmaps { .. }
    ));
    assert!(matches!(commands[2], FrameCommand::DrawTextureRegion { .. }));
    assert_eq!(commands.len(), 3);
}

#[test]
fn shader_commands_are_recorded() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    service.open_window(1, &config()).expect("窗口应可创建");
    let shader = service
        .load_shader(1, Some("shader.vs"), "shader.fs")
        .expect("应可加载着色器");
    service.begin_frame(1).expect("应可开始帧");
    service
        .set_shader_value(1, shader, "resolution", ShaderValue::Vec2(320.0, 200.0))
        .expect("应可设置 uniform");
    service
        .begin_shader_mode(1, shader)
        .expect("应可进入着色器模式");
    service.end_shader_mode(1).expect("应可退出着色器模式");
    service.end_frame(1).expect("应可结束帧");
    let commands = recorder.commands();
    assert!(matches!(commands[0], FrameCommand::SetShaderValue { .. }));
    assert!(matches!(commands[1], FrameCommand::BeginShader { .. }));
    assert!(matches!(commands[2], FrameCommand::EndShader));
    assert_eq!(commands.len(), 3);
}

#[test]
fn screen_capture_and_export_are_recorded() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    service.open_window(1, &config()).expect("窗口应可创建");
    assert!(matches!(
        service.capture_screen(1),
        Err(GraphicsError::FrameNotOpen)
    ));
    service.begin_frame(1).expect("应可开始帧");
    let image = service.capture_screen(1).expect("应可截屏");
    assert_eq!(
        service.image_size(1, image).expect("应可读取图像尺寸"),
        (320, 200)
    );
    service
        .export_image(1, image, "shot.png")
        .expect("应可导出图像");
    service.end_frame(1).expect("应可结束帧");
    service.close_window(1).expect("应可关闭窗口");
    assert_eq!(recorder.exports(), vec!["shot.png".to_string()]);
}

#[test]
fn text_fps_and_input_helpers_are_recorded() {
    let recorder = RecordingBackend::new();
    let service = GraphicsService::with_backend(Box::new(recorder.clone()));
    service.open_window(1, &config()).expect("窗口应可创建");

    assert!(service.measure_text(1, "ksl", 20).expect("应可测量文本") > 0);

    recorder.set_mouse_wheel(2.5);
    assert!((service.mouse_wheel(1).expect("应可读取滚轮") - 2.5).abs() < f32::EPSILON);

    recorder.push_char_pressed('a');
    recorder.push_char_pressed('b');
    assert_eq!(service.char_pressed(1).expect("应可读取字符"), Some('a'));
    assert_eq!(service.char_pressed(1).expect("应可读取字符"), Some('b'));
    assert_eq!(service.char_pressed(1).expect("应可读取字符"), None);

    recorder.push_key_pressed(Key::A);
    assert_eq!(service.key_pressed(1).expect("应可读取按键"), Some(Key::A));
    assert_eq!(service.key_pressed(1).expect("应可读取按键"), None);

    service
        .set_mouse_cursor(1, MouseCursor::IBeam)
        .expect("应可设置光标");
    assert_eq!(recorder.cursor(), MouseCursor::IBeam);

    service.begin_frame(1).expect("应可开始帧");
    service.draw_fps(1, 10, 20).expect("应可绘制 FPS");
    service.begin_scissor(1, 0, 0, 40, 30).expect("应可进入裁剪");
    service.end_scissor(1).expect("应可退出裁剪");
    service.end_frame(1).expect("应可结束帧");
    let commands = recorder.commands();
    assert!(matches!(commands[0], FrameCommand::DrawFPS { .. }));
    assert!(matches!(commands[1], FrameCommand::BeginScissor { .. }));
    assert!(matches!(commands[2], FrameCommand::EndScissor));
    assert_eq!(commands.len(), 3);
}
