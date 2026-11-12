//! raylib 图形后端实现.

mod keymap;

use std::collections::HashMap;
use std::ffi::c_int;
use std::path::Path;

use keymap::{key_code, key_from_code, mouse_button_code, mouse_cursor_code};
use ksl_catalog::graphics::{
    GraphicsError, Key, MouseButton, MouseCursor, TextureFilter, TextureWrap, WindowOption,
};
use ksl_raylib_sys::cstring;
use ksl_raylib_sys::graphics::{
    FLAG_FULLSCREEN_MODE, FLAG_VSYNC_HINT, FLAG_WINDOW_ALWAYS_RUN, FLAG_WINDOW_HIDDEN,
    FLAG_WINDOW_HIGHDPI, FLAG_WINDOW_MAXIMIZED, FLAG_WINDOW_RESIZABLE, FLAG_WINDOW_TOPMOST,
    FLAG_WINDOW_TRANSPARENT, FLAG_WINDOW_UNDECORATED, PIXELFORMAT_RGBA8, RlColor, RlImage,
    RlRectangle, RlRenderTexture2D, RlShader, RlTexture2D, RlVector2, SHADER_UNIFORM_FLOAT,
    SHADER_UNIFORM_INT, SHADER_UNIFORM_VEC2, SHADER_UNIFORM_VEC3, SHADER_UNIFORM_VEC4,
    TEXTURE_FILTER_POINT, TEXTURE_WRAP_CLAMP, TEXTURE_WRAP_MIRROR_CLAMP,
    TEXTURE_WRAP_MIRROR_REPEAT, TEXTURE_WRAP_REPEAT, rl_begin_drawing, rl_begin_render_texture,
    rl_begin_scissor_mode, rl_begin_shader_mode, rl_clear_background, rl_close_window,
    rl_draw_circle_lines_v, rl_draw_circle_v, rl_draw_fps, rl_draw_line_ex,
    rl_draw_rectangle_lines_ex, rl_draw_rectangle_pro, rl_draw_rectangle_rec,
    rl_draw_render_batch_active, rl_draw_text, rl_draw_texture_pro, rl_draw_texture_rec,
    rl_draw_triangle, rl_draw_triangle_lines_ex, rl_end_drawing, rl_end_render_texture,
    rl_end_scissor_mode, rl_end_shader_mode, rl_export_image, rl_gen_image_color,
    rl_gen_texture_mipmaps, rl_get_char_pressed, rl_get_frame_time, rl_get_image_color,
    rl_get_key_pressed, rl_get_mouse_delta, rl_get_mouse_position, rl_get_mouse_wheel_move,
    rl_get_screen_height, rl_get_screen_width, rl_get_shader_id_default,
    rl_get_shader_location, rl_image_draw_pixel, rl_image_format, rl_init_window,
    rl_is_key_down, rl_is_key_pressed, rl_is_key_released, rl_is_key_up,
    rl_is_mouse_button_down, rl_is_mouse_button_pressed, rl_is_mouse_button_released,
    rl_is_mouse_button_up, rl_is_shader_valid, rl_is_texture_valid, rl_is_window_ready,
    rl_load_image, rl_load_image_from_screen, rl_load_render_texture, rl_load_shader,
    rl_load_texture, rl_load_texture_from_image, rl_measure_text, rl_set_config_flags,
    rl_set_mouse_cursor, rl_set_shader_value, rl_set_shader_value_texture, rl_set_target_fps,
    rl_set_texture_filter, rl_set_texture_wrap, rl_unload_image, rl_unload_render_texture,
    rl_unload_shader, rl_unload_texture, rl_window_should_close,
};

use crate::backend::{GraphicsBackend, InputState, WindowConfig};
use crate::value::{Color, Rectangle, ShaderValue, Vector2};

/// raylib 图形后端.
#[derive(Debug)]
pub(crate) struct RaylibBackend {
    open: bool,
    next_resource: u64,
    images: HashMap<u64, RlImage>,
    textures: HashMap<u64, RlTexture2D>,
    render_textures: HashMap<u64, RlRenderTexture2D>,
    shaders: HashMap<u64, RlShader>,
}

// 图像句柄内的像素指针只由 raylib 使用; 后端调用由服务层互斥串行化.
unsafe impl Send for RaylibBackend {}

impl Default for RaylibBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl RaylibBackend {
    /// 新建后端; 此时尚未创建窗口.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            open: false,
            next_resource: 1,
            images: HashMap::new(),
            textures: HashMap::new(),
            render_textures: HashMap::new(),
            shaders: HashMap::new(),
        }
    }
}

impl GraphicsBackend for RaylibBackend {
    fn open_window(&mut self, config: &WindowConfig) -> Result<(), GraphicsError> {
        if self.open {
            return Err(GraphicsError::AlreadyInitialized);
        }
        if config.width <= 0 || config.height <= 0 {
            return Err(GraphicsError::Backend("窗口尺寸必须为正".to_string()));
        }
        let Some(title) = cstring(&config.title) else {
            return Err(GraphicsError::Backend("窗口标题包含 NUL".to_string()));
        };
        let flags = config
            .options
            .iter()
            .copied()
            .fold(0, |flags, option| flags | option_flag(option));
        unsafe {
            rl_set_config_flags(flags);
            rl_init_window(config.width, config.height, title.as_ptr());
        }
        if !unsafe { rl_is_window_ready() } {
            unsafe { rl_close_window() };
            return Err(GraphicsError::Backend("窗口初始化失败".to_string()));
        }
        self.open = true;
        self.images.clear();
        self.textures.clear();
        self.render_textures.clear();
        self.shaders.clear();
        Ok(())
    }

    fn close_window(&mut self) {
        if self.open {
            unsafe { rl_draw_render_batch_active() };
            for (_, shader) in self.shaders.drain() {
                unsafe { rl_unload_shader(shader) };
            }
            for (_, texture) in self.textures.drain() {
                unsafe { rl_unload_texture(texture) };
            }
            for (_, target) in self.render_textures.drain() {
                unsafe { rl_unload_render_texture(target) };
            }
            unsafe { rl_close_window() };
            self.open = false;
        }
        for (_, image) in self.images.drain() {
            unsafe { rl_unload_image(image) };
        }
    }

    fn window_should_close(&self) -> bool {
        if self.open {
            unsafe { rl_window_should_close() }
        } else {
            true
        }
    }

    fn set_target_fps(&mut self, fps: i32) {
        if self.open {
            unsafe { rl_set_target_fps(fps) };
        }
    }

    fn frame_time(&self) -> f32 {
        if self.open {
            unsafe { rl_get_frame_time() }
        } else {
            0.0
        }
    }

    fn screen_size(&self) -> (i32, i32) {
        if self.open {
            unsafe { (rl_get_screen_width(), rl_get_screen_height()) }
        } else {
            (0, 0)
        }
    }

    fn begin_frame(&mut self) -> Result<(), GraphicsError> {
        unsafe { rl_begin_drawing() };
        Ok(())
    }

    fn end_frame(&mut self) -> Result<(), GraphicsError> {
        unsafe { rl_end_drawing() };
        Ok(())
    }

    fn clear_background(&mut self, color: Color) -> Result<(), GraphicsError> {
        unsafe {
            rl_clear_background(RlColor {
                r: color.r,
                g: color.g,
                b: color.b,
                a: color.a,
            });
        }
        Ok(())
    }

    fn draw_line(&mut self, start: Vector2, end: Vector2, thickness: f32, color: Color) {
        unsafe {
            rl_draw_line_ex(rl_vector(start), rl_vector(end), thickness, rl_color(color));
        }
    }

    fn draw_rectangle(&mut self, rect: Rectangle, color: Color) {
        unsafe { rl_draw_rectangle_rec(rl_rectangle(rect), rl_color(color)) };
    }

    fn draw_rectangle_lines(&mut self, rect: Rectangle, thickness: f32, color: Color) {
        unsafe {
            rl_draw_rectangle_lines_ex(rl_rectangle(rect), thickness, rl_color(color));
        }
    }

    fn draw_rectangle_rotated(
        &mut self,
        rect: Rectangle,
        origin: Vector2,
        rotation: f32,
        color: Color,
    ) {
        // raylib 把 rec 的坐标当作旋转中心, 并把 origin 从左上角减去;
        // 本接口的 rect 是左上角, origin 相对 rect, 因此先平移 rect.
        let positioned = Rectangle {
            x: rect.x + origin.x,
            y: rect.y + origin.y,
            ..rect
        };
        unsafe {
            rl_draw_rectangle_pro(
                rl_rectangle(positioned),
                rl_vector(origin),
                rotation.to_degrees(),
                rl_color(color),
            );
        }
    }

    fn draw_circle(&mut self, center: Vector2, radius: f32, color: Color) {
        unsafe { rl_draw_circle_v(rl_vector(center), radius, rl_color(color)) };
    }

    fn draw_circle_lines(&mut self, center: Vector2, radius: f32, color: Color) {
        unsafe { rl_draw_circle_lines_v(rl_vector(center), radius, rl_color(color)) };
    }

    fn draw_triangle(&mut self, a: Vector2, b: Vector2, c: Vector2, color: Color) {
        unsafe {
            rl_draw_triangle(rl_vector(a), rl_vector(b), rl_vector(c), rl_color(color));
        }
    }

    fn draw_triangle_lines(
        &mut self,
        a: Vector2,
        b: Vector2,
        c: Vector2,
        thickness: f32,
        color: Color,
    ) {
        unsafe {
            rl_draw_triangle_lines_ex(
                rl_vector(a),
                rl_vector(b),
                rl_vector(c),
                thickness,
                rl_color(color),
            );
        }
    }

    fn draw_text(&mut self, text: &str, x: i32, y: i32, size: i32, color: Color) {
        let Some(text) = cstring(text) else {
            return;
        };
        unsafe { rl_draw_text(text.as_ptr(), x, y, size, rl_color(color)) };
    }

    fn measure_text(&self, text: &str, size: i32) -> Result<i32, GraphicsError> {
        let Some(text) = cstring(text) else {
            return Err(GraphicsError::Backend("文本包含 NUL".to_string()));
        };
        Ok(unsafe { rl_measure_text(text.as_ptr(), size) })
    }

    fn draw_fps(&mut self, x: i32, y: i32) {
        unsafe { rl_draw_fps(x, y) };
    }

    fn load_image(&mut self, path: &str) -> Result<u64, GraphicsError> {
        let Some(path) = cstring(path) else {
            return Err(GraphicsError::Backend("图像路径包含 NUL".to_string()));
        };
        let mut image = unsafe { rl_load_image(path.as_ptr()) };
        if image.data.is_null() || image.width <= 0 || image.height <= 0 {
            return Err(GraphicsError::Backend(format!(
                "无法加载图像 {}",
                path.to_string_lossy()
            )));
        }
        unsafe { rl_image_format(&raw mut image, PIXELFORMAT_RGBA8) };
        let id = self.allocate_id();
        self.images.insert(id, image);
        Ok(id)
    }

    fn create_image(
        &mut self,
        width: i32,
        height: i32,
        color: Color,
    ) -> Result<u64, GraphicsError> {
        if width <= 0 || height <= 0 {
            return Err(GraphicsError::Backend("图像尺寸必须为正".to_string()));
        }
        let image = unsafe { rl_gen_image_color(width, height, rl_color(color)) };
        if image.data.is_null() || image.width <= 0 || image.height <= 0 {
            return Err(GraphicsError::Backend("无法创建图像".to_string()));
        }
        let id = self.allocate_id();
        self.images.insert(id, image);
        Ok(id)
    }

    fn unload_image(&mut self, id: u64) {
        if let Some(image) = self.images.remove(&id) {
            unsafe { rl_unload_image(image) };
        }
    }

    fn image_size(&self, id: u64) -> Result<(i32, i32), GraphicsError> {
        let image = self.images.get(&id).ok_or(GraphicsError::InvalidResource)?;
        Ok((image.width, image.height))
    }

    fn image_color(&self, id: u64, x: i32, y: i32) -> Result<Color, GraphicsError> {
        let image = self.images.get(&id).ok_or(GraphicsError::InvalidResource)?;
        require_pixel(image.width, image.height, x, y)?;
        let color = unsafe { rl_get_image_color(*image, x, y) };
        Ok(Color {
            r: color.r,
            g: color.g,
            b: color.b,
            a: color.a,
        })
    }

    fn set_image_color(
        &mut self,
        id: u64,
        x: i32,
        y: i32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        let image = self.images.get_mut(&id).ok_or(GraphicsError::InvalidResource)?;
        require_pixel(image.width, image.height, x, y)?;
        unsafe { rl_image_draw_pixel(image, x, y, rl_color(color)) };
        Ok(())
    }

    fn create_texture(&mut self, image_id: u64) -> Result<u64, GraphicsError> {
        let image = *self
            .images
            .get(&image_id)
            .ok_or(GraphicsError::InvalidResource)?;
        let texture = unsafe { rl_load_texture_from_image(image) };
        if !unsafe { rl_is_texture_valid(texture) } {
            return Err(GraphicsError::Backend("无法从图像创建纹理".to_string()));
        }
        configure_texture(texture);
        let id = self.allocate_id();
        self.textures.insert(id, texture);
        Ok(id)
    }

    fn load_texture(&mut self, path: &str) -> Result<u64, GraphicsError> {
        let Some(path) = cstring(path) else {
            return Err(GraphicsError::Backend("纹理路径包含 NUL".to_string()));
        };
        let texture = unsafe { rl_load_texture(path.as_ptr()) };
        if !unsafe { rl_is_texture_valid(texture) } {
            return Err(GraphicsError::Backend(format!(
                "无法加载纹理 {}",
                path.to_string_lossy()
            )));
        }
        configure_texture(texture);
        let id = self.allocate_id();
        self.textures.insert(id, texture);
        Ok(id)
    }

    fn unload_texture(&mut self, id: u64) {
        if self.textures.contains_key(&id) {
            unsafe { rl_draw_render_batch_active() };
        }
        if let Some(texture) = self.textures.remove(&id) {
            unsafe { rl_unload_texture(texture) };
        }
    }

    fn texture_size(&self, id: u64) -> Result<(i32, i32), GraphicsError> {
        let texture = self.textures.get(&id).ok_or(GraphicsError::InvalidResource)?;
        Ok((texture.width, texture.height))
    }

    fn draw_texture_region(
        &mut self,
        id: u64,
        source: Rectangle,
        dest: Rectangle,
        origin: Vector2,
        rotation: f32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        let texture = self.textures.get(&id).ok_or(GraphicsError::InvalidResource)?;
        // raylib 把 dstrec 的坐标当作旋转中心; 本接口的 dest 是左上角,
        // origin 相对 dest, 因此先平移 dest.
        let positioned = Rectangle {
            x: dest.x + origin.x,
            y: dest.y + origin.y,
            ..dest
        };
        unsafe {
            rl_draw_texture_pro(
                *texture,
                rl_rectangle(source),
                rl_rectangle(positioned),
                rl_vector(origin),
                rotation.to_degrees(),
                rl_color(color),
            );
        }
        Ok(())
    }

    fn set_texture_filter(
        &mut self,
        id: u64,
        filter: TextureFilter,
    ) -> Result<(), GraphicsError> {
        let texture = self.textures.get(&id).ok_or(GraphicsError::InvalidResource)?;
        // 先提交已记录的绘制, 避免帧末统一刷新时用新状态重绘旧批次.
        unsafe { rl_draw_render_batch_active() };
        unsafe { rl_set_texture_filter(*texture, filter_code(filter)) };
        Ok(())
    }

    fn set_texture_wrap(&mut self, id: u64, wrap: TextureWrap) -> Result<(), GraphicsError> {
        let texture = self.textures.get(&id).ok_or(GraphicsError::InvalidResource)?;
        unsafe { rl_draw_render_batch_active() };
        unsafe { rl_set_texture_wrap(*texture, wrap_code(wrap)) };
        Ok(())
    }

    fn gen_texture_mipmaps(&mut self, id: u64) -> Result<(), GraphicsError> {
        let texture = self
            .textures
            .get_mut(&id)
            .ok_or(GraphicsError::InvalidResource)?;
        unsafe { rl_gen_texture_mipmaps(texture) };
        Ok(())
    }

    fn load_render_texture(&mut self, width: i32, height: i32) -> Result<u64, GraphicsError> {
        if width <= 0 || height <= 0 {
            return Err(GraphicsError::Backend("渲染纹理尺寸必须为正".to_string()));
        }
        let target = unsafe { rl_load_render_texture(width, height) };
        if target.id == 0 {
            return Err(GraphicsError::Backend("无法创建渲染纹理".to_string()));
        }
        configure_texture(target.texture);
        let id = self.allocate_id();
        self.render_textures.insert(id, target);
        Ok(id)
    }

    fn unload_render_texture(&mut self, id: u64) {
        if self.render_textures.contains_key(&id) {
            unsafe { rl_draw_render_batch_active() };
        }
        if let Some(target) = self.render_textures.remove(&id) {
            unsafe { rl_unload_render_texture(target) };
        }
    }

    fn begin_render_texture(&mut self, id: u64) -> Result<(), GraphicsError> {
        let target = *self
            .render_textures
            .get(&id)
            .ok_or(GraphicsError::InvalidResource)?;
        unsafe { rl_begin_render_texture(target) };
        Ok(())
    }

    fn end_render_texture(&mut self) {
        unsafe { rl_end_render_texture() };
    }

    #[expect(clippy::cast_precision_loss)]
    fn draw_render_texture(
        &mut self,
        id: u64,
        position: Vector2,
        color: Color,
    ) -> Result<(), GraphicsError> {
        let target = *self
            .render_textures
            .get(&id)
            .ok_or(GraphicsError::InvalidResource)?;
        // 渲染纹理的源坐标上下翻转; 直接绘制会与屏幕坐标方向相反.
        let source = RlRectangle {
            x: 0.0,
            y: 0.0,
            width: target.texture.width as f32,
            height: -(target.texture.height as f32),
        };
        unsafe {
            rl_draw_texture_rec(target.texture, source, rl_vector(position), rl_color(color));
        }
        Ok(())
    }

    fn set_render_texture_filter(
        &mut self,
        id: u64,
        filter: TextureFilter,
    ) -> Result<(), GraphicsError> {
        let target = *self
            .render_textures
            .get(&id)
            .ok_or(GraphicsError::InvalidResource)?;
        unsafe { rl_draw_render_batch_active() };
        unsafe { rl_set_texture_filter(target.texture, filter_code(filter)) };
        Ok(())
    }

    fn load_shader(
        &mut self,
        vertex_path: Option<&str>,
        fragment_path: &str,
    ) -> Result<u64, GraphicsError> {
        if let Some(path) = vertex_path
            && !Path::new(path).is_file()
        {
            return Err(GraphicsError::Backend(format!("无法读取顶点着色器 {path}")));
        }
        if !Path::new(fragment_path).is_file() {
            return Err(GraphicsError::Backend(format!(
                "无法读取片段着色器 {fragment_path}"
            )));
        }
        let vertex =
            match vertex_path {
                Some(path) => Some(cstring(path).ok_or_else(|| {
                    GraphicsError::Backend("顶点着色器路径包含 NUL".to_string())
                })?),
                None => None,
            };
        let fragment = cstring(fragment_path)
            .ok_or_else(|| GraphicsError::Backend("片段着色器路径包含 NUL".to_string()))?;
        let vertex_ptr = vertex.as_ref().map_or(std::ptr::null(), |path| path.as_ptr());
        let shader = unsafe { rl_load_shader(vertex_ptr, fragment.as_ptr()) };
        if !unsafe { rl_is_shader_valid(shader) }
            || shader.id == unsafe { rl_get_shader_id_default() }
        {
            unsafe { rl_unload_shader(shader) };
            return Err(GraphicsError::Backend(format!(
                "无法加载着色器 {}",
                fragment.to_string_lossy()
            )));
        }
        let id = self.allocate_id();
        self.shaders.insert(id, shader);
        Ok(id)
    }

    fn unload_shader(&mut self, id: u64) {
        if self.shaders.contains_key(&id) {
            unsafe { rl_draw_render_batch_active() };
        }
        if let Some(shader) = self.shaders.remove(&id) {
            unsafe { rl_unload_shader(shader) };
        }
    }

    fn set_shader_value(
        &mut self,
        id: u64,
        name: &str,
        value: ShaderValue,
    ) -> Result<(), GraphicsError> {
        let shader = *self.shaders.get(&id).ok_or(GraphicsError::InvalidResource)?;
        let Some(name_c) = cstring(name) else {
            return Err(GraphicsError::InvalidUniform(name.to_string()));
        };
        let location = unsafe { rl_get_shader_location(shader, name_c.as_ptr()) };
        if location < 0 {
            return Err(GraphicsError::InvalidUniform(name.to_string()));
        }
        // 先提交已记录的绘制, 避免帧末统一刷新时用新 uniform 重绘旧批次.
        unsafe { rl_draw_render_batch_active() };
        match value {
            ShaderValue::Float(value) => {
                let data = [value];
                unsafe {
                    rl_set_shader_value(
                        shader,
                        location,
                        data.as_ptr().cast(),
                        SHADER_UNIFORM_FLOAT,
                    );
                }
            },
            ShaderValue::Vec2(x, y) => {
                let data = [x, y];
                unsafe {
                    rl_set_shader_value(
                        shader,
                        location,
                        data.as_ptr().cast(),
                        SHADER_UNIFORM_VEC2,
                    );
                }
            },
            ShaderValue::Vec3(x, y, z) => {
                let data = [x, y, z];
                unsafe {
                    rl_set_shader_value(
                        shader,
                        location,
                        data.as_ptr().cast(),
                        SHADER_UNIFORM_VEC3,
                    );
                }
            },
            ShaderValue::Vec4(x, y, z, w) => {
                let data = [x, y, z, w];
                unsafe {
                    rl_set_shader_value(
                        shader,
                        location,
                        data.as_ptr().cast(),
                        SHADER_UNIFORM_VEC4,
                    );
                }
            },
            ShaderValue::Int(value) => {
                let data = [value];
                unsafe {
                    rl_set_shader_value(
                        shader,
                        location,
                        data.as_ptr().cast(),
                        SHADER_UNIFORM_INT,
                    );
                }
            },
            ShaderValue::Texture(texture_id) => {
                let texture = *self
                    .textures
                    .get(&texture_id)
                    .ok_or(GraphicsError::InvalidResource)?;
                unsafe { rl_set_shader_value_texture(shader, location, texture) };
            },
        }
        Ok(())
    }

    fn begin_shader_mode(&mut self, id: u64) -> Result<(), GraphicsError> {
        let shader = *self.shaders.get(&id).ok_or(GraphicsError::InvalidResource)?;
        unsafe { rl_draw_render_batch_active() };
        unsafe { rl_begin_shader_mode(shader) };
        Ok(())
    }

    fn end_shader_mode(&mut self) {
        unsafe { rl_draw_render_batch_active() };
        unsafe { rl_end_shader_mode() };
    }

    fn capture_screen(&mut self) -> Result<u64, GraphicsError> {
        unsafe { rl_draw_render_batch_active() };
        let image = unsafe { rl_load_image_from_screen() };
        if image.data.is_null() || image.width <= 0 || image.height <= 0 {
            return Err(GraphicsError::Backend("截取屏幕失败".to_string()));
        }
        let id = self.allocate_id();
        self.images.insert(id, image);
        Ok(id)
    }

    fn export_image(&mut self, id: u64, path: &str) -> Result<(), GraphicsError> {
        let Some(image) = self.images.get(&id).copied() else {
            return Err(GraphicsError::InvalidResource);
        };
        if path.is_empty() {
            return Err(GraphicsError::Backend("导出路径不能为空".to_string()));
        }
        let Some(path) = cstring(path) else {
            return Err(GraphicsError::Backend("导出路径包含 NUL".to_string()));
        };
        if unsafe { rl_export_image(image, path.as_ptr()) } {
            Ok(())
        } else {
            Err(GraphicsError::Backend("导出图像失败".to_string()))
        }
    }

    fn key_state(&self, key: Key) -> InputState {
        let code = key_code(key);
        unsafe {
            InputState {
                pressed: rl_is_key_pressed(code),
                down: rl_is_key_down(code),
                released: rl_is_key_released(code),
                up: rl_is_key_up(code),
            }
        }
    }

    fn mouse_button_state(&self, button: MouseButton) -> InputState {
        let code = mouse_button_code(button);
        unsafe {
            InputState {
                pressed: rl_is_mouse_button_pressed(code),
                down: rl_is_mouse_button_down(code),
                released: rl_is_mouse_button_released(code),
                up: rl_is_mouse_button_up(code),
            }
        }
    }

    fn mouse_position(&self) -> Vector2 {
        let position = unsafe { rl_get_mouse_position() };
        Vector2 {
            x: position.x,
            y: position.y,
        }
    }

    fn mouse_delta(&self) -> Vector2 {
        let delta = unsafe { rl_get_mouse_delta() };
        Vector2 {
            x: delta.x,
            y: delta.y,
        }
    }

    fn mouse_wheel(&self) -> f32 {
        unsafe { rl_get_mouse_wheel_move() }
    }

    fn char_pressed(&mut self) -> Option<char> {
        let code = unsafe { rl_get_char_pressed() };
        if code <= 0 {
            return None;
        }
        u32::try_from(code).ok().and_then(char::from_u32)
    }

    fn key_pressed(&mut self) -> Option<Key> {
        key_from_code(unsafe { rl_get_key_pressed() })
    }

    fn set_mouse_cursor(&mut self, cursor: MouseCursor) {
        unsafe { rl_set_mouse_cursor(mouse_cursor_code(cursor)) };
    }

    fn begin_scissor(&mut self, x: i32, y: i32, width: i32, height: i32) {
        unsafe {
            rl_draw_render_batch_active();
            rl_begin_scissor_mode(x, y, width, height);
        }
    }

    fn end_scissor(&mut self) {
        unsafe {
            rl_draw_render_batch_active();
            rl_end_scissor_mode();
        }
    }
}

impl RaylibBackend {
    fn allocate_id(&mut self) -> u64 {
        let id = self.next_resource;
        self.next_resource += 1;
        id
    }
}

fn rl_color(color: Color) -> RlColor {
    RlColor {
        r: color.r,
        g: color.g,
        b: color.b,
        a: color.a,
    }
}

fn rl_vector(value: Vector2) -> RlVector2 {
    RlVector2 {
        x: value.x,
        y: value.y,
    }
}

fn rl_rectangle(value: Rectangle) -> RlRectangle {
    RlRectangle {
        x: value.x,
        y: value.y,
        width: value.width,
        height: value.height,
    }
}

fn filter_code(filter: TextureFilter) -> c_int {
    match filter {
        TextureFilter::Point => 0,
        TextureFilter::Bilinear => 1,
        TextureFilter::Trilinear => 2,
        TextureFilter::Anisotropic4x => 3,
        TextureFilter::Anisotropic8x => 4,
        TextureFilter::Anisotropic16x => 5,
    }
}

fn wrap_code(wrap: TextureWrap) -> c_int {
    match wrap {
        TextureWrap::Repeat => TEXTURE_WRAP_REPEAT,
        TextureWrap::Clamp => TEXTURE_WRAP_CLAMP,
        TextureWrap::MirrorRepeat => TEXTURE_WRAP_MIRROR_REPEAT,
        TextureWrap::MirrorClamp => TEXTURE_WRAP_MIRROR_CLAMP,
    }
}

/// 设置纹理的默认采样状态.
fn configure_texture(texture: RlTexture2D) {
    unsafe {
        rl_set_texture_filter(texture, TEXTURE_FILTER_POINT);
        rl_set_texture_wrap(texture, TEXTURE_WRAP_CLAMP);
    }
}

/// 检查像素坐标是否位于图像内.
fn require_pixel(width: i32, height: i32, x: i32, y: i32) -> Result<(), GraphicsError> {
    if x < 0 || x >= width || y < 0 || y >= height {
        return Err(GraphicsError::PixelOutOfBounds);
    }
    Ok(())
}

/// 窗口选项对应的 raylib 配置标志.
fn option_flag(option: WindowOption) -> u32 {
    match option {
        WindowOption::Resizable => FLAG_WINDOW_RESIZABLE,
        WindowOption::Fullscreen => FLAG_FULLSCREEN_MODE,
        WindowOption::Maximized => FLAG_WINDOW_MAXIMIZED,
        WindowOption::Topmost => FLAG_WINDOW_TOPMOST,
        WindowOption::Hidden => FLAG_WINDOW_HIDDEN,
        WindowOption::Undecorated => FLAG_WINDOW_UNDECORATED,
        WindowOption::Transparent => FLAG_WINDOW_TRANSPARENT,
        WindowOption::Vsync => FLAG_VSYNC_HINT,
        WindowOption::HighDpi => FLAG_WINDOW_HIGHDPI,
        WindowOption::AlwaysRun => FLAG_WINDOW_ALWAYS_RUN,
    }
}
