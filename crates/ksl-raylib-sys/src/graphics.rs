//! raylib 图形 C 接口.
//!
//! 结构体布局与 raylib.h 一致; 只声明当前后端使用的接口.

use std::ffi::{c_char, c_int, c_uint, c_void};

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RlColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RlVector2 {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RlRectangle {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RlTexture2D {
    pub id: c_uint,
    pub width: c_int,
    pub height: c_int,
    pub mipmaps: c_int,
    pub format: c_int,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RlImage {
    pub data: *mut c_void,
    pub width: c_int,
    pub height: c_int,
    pub mipmaps: c_int,
    pub format: c_int,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RlShader {
    pub id: c_uint,
    pub locs: *mut c_int,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RlRenderTexture2D {
    pub id: c_uint,
    pub texture: RlTexture2D,
    pub depth: RlTexture2D,
}

/// `SetConfigFlags` 的窗口标志.
pub const FLAG_FULLSCREEN_MODE: c_uint = 0x0000_0002;
pub const FLAG_WINDOW_RESIZABLE: c_uint = 0x0000_0004;
pub const FLAG_WINDOW_UNDECORATED: c_uint = 0x0000_0008;
pub const FLAG_WINDOW_TRANSPARENT: c_uint = 0x0000_0010;
pub const FLAG_VSYNC_HINT: c_uint = 0x0000_0040;
pub const FLAG_WINDOW_HIDDEN: c_uint = 0x0000_0080;
pub const FLAG_WINDOW_ALWAYS_RUN: c_uint = 0x0000_0100;
pub const FLAG_WINDOW_MAXIMIZED: c_uint = 0x0000_0400;
pub const FLAG_WINDOW_TOPMOST: c_uint = 0x0000_1000;
pub const FLAG_WINDOW_HIGHDPI: c_uint = 0x0000_2000;

/// `PIXELFORMAT_UNCOMPRESSED_R8G8B8A8`.
pub const PIXELFORMAT_RGBA8: c_int = 7;

/// `TEXTURE_FILTER_POINT`.
pub const TEXTURE_FILTER_POINT: c_int = 0;

/// `TEXTURE_WRAP_REPEAT`.
pub const TEXTURE_WRAP_REPEAT: c_int = 0;
/// `TEXTURE_WRAP_CLAMP`.
pub const TEXTURE_WRAP_CLAMP: c_int = 1;
/// `TEXTURE_WRAP_MIRROR_REPEAT`.
pub const TEXTURE_WRAP_MIRROR_REPEAT: c_int = 2;
/// `TEXTURE_WRAP_MIRROR_CLAMP`.
pub const TEXTURE_WRAP_MIRROR_CLAMP: c_int = 3;

/// `SHADER_UNIFORM_FLOAT`.
pub const SHADER_UNIFORM_FLOAT: c_int = 0;
/// `SHADER_UNIFORM_VEC2`.
pub const SHADER_UNIFORM_VEC2: c_int = 1;
/// `SHADER_UNIFORM_VEC3`.
pub const SHADER_UNIFORM_VEC3: c_int = 2;
/// `SHADER_UNIFORM_VEC4`.
pub const SHADER_UNIFORM_VEC4: c_int = 3;
/// `SHADER_UNIFORM_INT`.
pub const SHADER_UNIFORM_INT: c_int = 4;

unsafe extern "C" {

    #[link_name = "SetConfigFlags"]
    pub fn rl_set_config_flags(flags: c_uint);
    #[link_name = "InitWindow"]
    pub fn rl_init_window(width: c_int, height: c_int, title: *const c_char);
    #[link_name = "IsWindowReady"]
    pub fn rl_is_window_ready() -> bool;
    #[link_name = "CloseWindow"]
    pub fn rl_close_window();
    #[link_name = "WindowShouldClose"]
    pub fn rl_window_should_close() -> bool;
    #[link_name = "SetTargetFPS"]
    pub fn rl_set_target_fps(fps: c_int);
    #[link_name = "GetFrameTime"]
    pub fn rl_get_frame_time() -> f32;
    #[link_name = "GetScreenWidth"]
    pub fn rl_get_screen_width() -> c_int;
    #[link_name = "GetScreenHeight"]
    pub fn rl_get_screen_height() -> c_int;
    #[link_name = "BeginDrawing"]
    pub fn rl_begin_drawing();
    #[link_name = "EndDrawing"]
    pub fn rl_end_drawing();
    #[link_name = "ClearBackground"]
    pub fn rl_clear_background(color: RlColor);

    #[link_name = "DrawLineEx"]
    pub fn rl_draw_line_ex(start: RlVector2, end: RlVector2, thick: f32, color: RlColor);
    #[link_name = "DrawRectangleRec"]
    pub fn rl_draw_rectangle_rec(rect: RlRectangle, color: RlColor);
    #[link_name = "DrawRectangleLinesEx"]
    pub fn rl_draw_rectangle_lines_ex(rect: RlRectangle, thick: f32, color: RlColor);
    #[link_name = "DrawRectanglePro"]
    pub fn rl_draw_rectangle_pro(
        rect: RlRectangle,
        origin: RlVector2,
        rotation: f32,
        color: RlColor,
    );
    #[link_name = "DrawCircleV"]
    pub fn rl_draw_circle_v(center: RlVector2, radius: f32, color: RlColor);
    #[link_name = "DrawCircleLinesV"]
    pub fn rl_draw_circle_lines_v(center: RlVector2, radius: f32, color: RlColor);
    #[link_name = "DrawTriangle"]
    pub fn rl_draw_triangle(a: RlVector2, b: RlVector2, c: RlVector2, color: RlColor);
    #[link_name = "DrawTriangleLinesEx"]
    pub fn rl_draw_triangle_lines_ex(
        a: RlVector2,
        b: RlVector2,
        c: RlVector2,
        thick: f32,
        color: RlColor,
    );
    #[link_name = "rlDrawRenderBatchActive"]
    pub fn rl_draw_render_batch_active();
    #[link_name = "LoadImageFromScreen"]
    pub fn rl_load_image_from_screen() -> RlImage;

    #[link_name = "DrawText"]
    pub fn rl_draw_text(text: *const c_char, x: c_int, y: c_int, size: c_int, color: RlColor);
    #[link_name = "MeasureText"]
    pub fn rl_measure_text(text: *const c_char, size: c_int) -> c_int;
    #[link_name = "DrawFPS"]
    pub fn rl_draw_fps(x: c_int, y: c_int);
    #[link_name = "GetFPS"]
    pub fn rl_get_fps() -> c_int;

    #[link_name = "LoadTexture"]
    pub fn rl_load_texture(path: *const c_char) -> RlTexture2D;
    #[link_name = "LoadTextureFromImage"]
    pub fn rl_load_texture_from_image(image: RlImage) -> RlTexture2D;
    #[link_name = "IsTextureValid"]
    pub fn rl_is_texture_valid(texture: RlTexture2D) -> bool;
    #[link_name = "UnloadTexture"]
    pub fn rl_unload_texture(texture: RlTexture2D);
    #[link_name = "DrawTextureRec"]
    pub fn rl_draw_texture_rec(
        texture: RlTexture2D,
        source: RlRectangle,
        position: RlVector2,
        tint: RlColor,
    );
    #[link_name = "DrawTexturePro"]
    pub fn rl_draw_texture_pro(
        texture: RlTexture2D,
        source: RlRectangle,
        dest: RlRectangle,
        origin: RlVector2,
        rotation: f32,
        tint: RlColor,
    );
    #[link_name = "SetTextureFilter"]
    pub fn rl_set_texture_filter(texture: RlTexture2D, filter: c_int);
    #[link_name = "SetTextureWrap"]
    pub fn rl_set_texture_wrap(texture: RlTexture2D, wrap: c_int);
    #[link_name = "GenTextureMipmaps"]
    pub fn rl_gen_texture_mipmaps(texture: *mut RlTexture2D);

    #[link_name = "LoadImage"]
    pub fn rl_load_image(file_name: *const c_char) -> RlImage;
    #[link_name = "UnloadImage"]
    pub fn rl_unload_image(image: RlImage);
    #[link_name = "GenImageColor"]
    pub fn rl_gen_image_color(width: c_int, height: c_int, color: RlColor) -> RlImage;
    #[link_name = "ImageFormat"]
    pub fn rl_image_format(image: *mut RlImage, new_format: c_int);
    #[link_name = "GetImageColor"]
    pub fn rl_get_image_color(image: RlImage, x: c_int, y: c_int) -> RlColor;
    #[link_name = "ImageDrawPixel"]
    pub fn rl_image_draw_pixel(image: *mut RlImage, x: c_int, y: c_int, color: RlColor);
    #[link_name = "ExportImage"]
    pub fn rl_export_image(image: RlImage, file_name: *const c_char) -> bool;

    #[link_name = "LoadShader"]
    pub fn rl_load_shader(
        vertex_file_name: *const c_char,
        fragment_file_name: *const c_char,
    ) -> RlShader;
    #[link_name = "IsShaderValid"]
    pub fn rl_is_shader_valid(shader: RlShader) -> bool;
    #[link_name = "rlGetShaderIdDefault"]
    pub fn rl_get_shader_id_default() -> c_uint;
    #[link_name = "UnloadShader"]
    pub fn rl_unload_shader(shader: RlShader);
    #[link_name = "GetShaderLocation"]
    pub fn rl_get_shader_location(shader: RlShader, uniform_name: *const c_char) -> c_int;
    #[link_name = "SetShaderValue"]
    pub fn rl_set_shader_value(
        shader: RlShader,
        location: c_int,
        value: *const c_void,
        uniform_type: c_int,
    );
    #[link_name = "SetShaderValueTexture"]
    pub fn rl_set_shader_value_texture(shader: RlShader, location: c_int, texture: RlTexture2D);
    #[link_name = "BeginShaderMode"]
    pub fn rl_begin_shader_mode(shader: RlShader);
    #[link_name = "EndShaderMode"]
    pub fn rl_end_shader_mode();
    #[link_name = "LoadRenderTexture"]
    pub fn rl_load_render_texture(width: c_int, height: c_int) -> RlRenderTexture2D;
    #[link_name = "UnloadRenderTexture"]
    pub fn rl_unload_render_texture(target: RlRenderTexture2D);
    #[link_name = "BeginTextureMode"]
    pub fn rl_begin_render_texture(target: RlRenderTexture2D);
    #[link_name = "EndTextureMode"]
    pub fn rl_end_render_texture();

    #[link_name = "IsKeyPressed"]
    pub fn rl_is_key_pressed(key: c_int) -> bool;
    #[link_name = "IsKeyDown"]
    pub fn rl_is_key_down(key: c_int) -> bool;
    #[link_name = "IsKeyReleased"]
    pub fn rl_is_key_released(key: c_int) -> bool;
    #[link_name = "IsKeyUp"]
    pub fn rl_is_key_up(key: c_int) -> bool;
    #[link_name = "IsMouseButtonPressed"]
    pub fn rl_is_mouse_button_pressed(button: c_int) -> bool;
    #[link_name = "IsMouseButtonDown"]
    pub fn rl_is_mouse_button_down(button: c_int) -> bool;
    #[link_name = "IsMouseButtonReleased"]
    pub fn rl_is_mouse_button_released(button: c_int) -> bool;
    #[link_name = "IsMouseButtonUp"]
    pub fn rl_is_mouse_button_up(button: c_int) -> bool;
    #[link_name = "GetMousePosition"]
    pub fn rl_get_mouse_position() -> RlVector2;
    #[link_name = "GetMouseDelta"]
    pub fn rl_get_mouse_delta() -> RlVector2;
    #[link_name = "GetMouseWheelMove"]
    pub fn rl_get_mouse_wheel_move() -> f32;
    #[link_name = "GetCharPressed"]
    pub fn rl_get_char_pressed() -> c_int;
    #[link_name = "GetKeyPressed"]
    pub fn rl_get_key_pressed() -> c_int;
    #[link_name = "SetMouseCursor"]
    pub fn rl_set_mouse_cursor(cursor: c_int);
    #[link_name = "BeginScissorMode"]
    pub fn rl_begin_scissor_mode(x: c_int, y: c_int, width: c_int, height: c_int);
    #[link_name = "EndScissorMode"]
    pub fn rl_end_scissor_mode();
}
