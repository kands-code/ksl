//! 无显示环境的录制后端.
//!
//! 记录窗口尺寸, 帧状态, 资源与绘制命令; 输入状态由测试设置.
//! 克隆共享同一份记录, 便于测试在服务之外读取.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ksl_catalog::graphics::{
    GraphicsError, Key, MouseButton, MouseCursor, TextureFilter, TextureWrap,
};
use parking_lot::Mutex;

use super::{FrameCommand, GraphicsBackend, InputState, WindowConfig};
use crate::value::{Color, Rectangle, ShaderValue, Vector2};

#[derive(Debug, Clone)]
pub(crate) struct RecordingBackend {
    inner: Arc<Mutex<RecordingState>>,
}

#[derive(Debug)]
struct RecordingState {
    open: bool,
    should_close: bool,
    frame_open: bool,
    frame_count: u64,
    frame_time: f32,
    screen: (i32, i32),
    keys: HashMap<Key, InputState>,
    buttons: HashMap<MouseButton, InputState>,
    mouse_position: Vector2,
    mouse_delta: Vector2,
    mouse_wheel: f32,
    chars: Vec<char>,
    key_queue: Vec<Key>,
    cursor: MouseCursor,
    commands: Vec<FrameCommand>,
    next_resource: u64,
    images: HashMap<u64, RecordingImage>,
    textures: HashMap<u64, (i32, i32)>,
    render_textures: HashMap<u64, (i32, i32)>,
    shaders: HashSet<u64>,
    exports: Vec<String>,
}

/// 录制后端的图像数据.
#[derive(Debug)]
struct RecordingImage {
    width: i32,
    height: i32,
    pixels: Vec<Color>,
}

impl Default for RecordingBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg_attr(not(test), allow(dead_code))]
impl RecordingBackend {
    /// 新建录制后端.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(RecordingState {
                open: false,
                should_close: false,
                frame_open: false,
                frame_count: 0,
                frame_time: 0.0,
                screen: (0, 0),
                keys: HashMap::new(),
                buttons: HashMap::new(),
                mouse_position: Vector2 { x: 0.0, y: 0.0 },
                mouse_delta: Vector2 { x: 0.0, y: 0.0 },
                mouse_wheel: 0.0,
                chars: Vec::new(),
                key_queue: Vec::new(),
                cursor: MouseCursor::Default,
                commands: Vec::new(),
                next_resource: 1,
                images: HashMap::new(),
                textures: HashMap::new(),
                render_textures: HashMap::new(),
                shaders: HashSet::new(),
                exports: Vec::new(),
            })),
        }
    }

    /// 已完成帧数.
    #[must_use]
    pub(crate) fn frame_count(&self) -> u64 {
        self.inner.lock().frame_count
    }

    /// 当前帧的绘制命令.
    #[must_use]
    pub(crate) fn commands(&self) -> Vec<FrameCommand> {
        self.inner.lock().commands.clone()
    }

    /// 已记录的图像导出路径.
    #[must_use]
    pub(crate) fn exports(&self) -> Vec<String> {
        self.inner.lock().exports.clone()
    }

    /// 设置本帧鼠标滚轮位移.
    pub(crate) fn set_mouse_wheel(&self, value: f32) {
        self.inner.lock().mouse_wheel = value;
    }

    /// 向字符输入队列加入字符.
    pub(crate) fn push_char_pressed(&self, value: char) {
        self.inner.lock().chars.push(value);
    }

    /// 向按键输入队列加入按键.
    pub(crate) fn push_key_pressed(&self, value: Key) {
        self.inner.lock().key_queue.push(value);
    }

    /// 当前鼠标光标.
    #[must_use]
    pub(crate) fn cursor(&self) -> MouseCursor {
        self.inner.lock().cursor
    }
}

impl GraphicsBackend for RecordingBackend {
    fn open_window(&mut self, config: &WindowConfig) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if state.open {
            return Err(GraphicsError::AlreadyInitialized);
        }
        state.screen = (config.width, config.height);
        state.open = true;
        state.should_close = false;
        state.images.clear();
        state.textures.clear();
        state.render_textures.clear();
        state.shaders.clear();
        Ok(())
    }

    fn close_window(&mut self) {
        let mut state = self.inner.lock();
        state.open = false;
        state.frame_open = false;
        state.images.clear();
        state.textures.clear();
        state.render_textures.clear();
        state.shaders.clear();
    }

    fn window_should_close(&self) -> bool {
        self.inner.lock().should_close
    }

    fn set_target_fps(&mut self, fps: i32) {
        let _ = fps;
    }

    fn frame_time(&self) -> f32 {
        self.inner.lock().frame_time
    }

    fn screen_size(&self) -> (i32, i32) {
        self.inner.lock().screen
    }

    fn begin_frame(&mut self) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if state.frame_open {
            return Err(GraphicsError::FrameAlreadyOpen);
        }
        state.frame_open = true;
        state.commands.clear();
        Ok(())
    }

    fn end_frame(&mut self) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.frame_open {
            return Err(GraphicsError::FrameNotOpen);
        }
        state.frame_open = false;
        state.frame_count += 1;
        Ok(())
    }

    fn clear_background(&mut self, color: Color) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.frame_open {
            return Err(GraphicsError::FrameNotOpen);
        }
        state.commands.push(FrameCommand::Clear(color));
        Ok(())
    }

    fn draw_line(&mut self, start: Vector2, end: Vector2, thickness: f32, color: Color) {
        self.inner.lock().commands.push(FrameCommand::Line {
            start,
            end,
            thickness,
            color,
        });
    }

    fn draw_rectangle(&mut self, rect: Rectangle, color: Color) {
        self.inner
            .lock()
            .commands
            .push(FrameCommand::Rectangle { rect, color });
    }

    fn draw_rectangle_lines(&mut self, rect: Rectangle, thickness: f32, color: Color) {
        self.inner.lock().commands.push(FrameCommand::RectangleLines {
            rect,
            thickness,
            color,
        });
    }

    fn draw_rectangle_rotated(
        &mut self,
        rect: Rectangle,
        origin: Vector2,
        rotation: f32,
        color: Color,
    ) {
        self.inner.lock().commands.push(FrameCommand::RectangleRotated {
            rect,
            origin,
            rotation,
            color,
        });
    }

    fn draw_circle(&mut self, center: Vector2, radius: f32, color: Color) {
        self.inner.lock().commands.push(FrameCommand::Circle {
            center,
            radius,
            color,
        });
    }

    fn draw_circle_lines(&mut self, center: Vector2, radius: f32, color: Color) {
        self.inner.lock().commands.push(FrameCommand::CircleLines {
            center,
            radius,
            color,
        });
    }

    fn draw_triangle(&mut self, a: Vector2, b: Vector2, c: Vector2, color: Color) {
        self.inner
            .lock()
            .commands
            .push(FrameCommand::Triangle { a, b, c, color });
    }

    fn draw_triangle_lines(
        &mut self,
        a: Vector2,
        b: Vector2,
        c: Vector2,
        thickness: f32,
        color: Color,
    ) {
        self.inner.lock().commands.push(FrameCommand::TriangleLines {
            a,
            b,
            c,
            thickness,
            color,
        });
    }

    fn draw_text(&mut self, text: &str, x: i32, y: i32, size: i32, color: Color) {
        self.inner.lock().commands.push(FrameCommand::Text {
            text: text.to_string(),
            x,
            y,
            size,
            color,
        });
    }

    fn measure_text(&self, text: &str, size: i32) -> Result<i32, GraphicsError> {
        let count = i32::try_from(text.chars().count())
            .map_err(|_| GraphicsError::Backend("文本过长".to_string()))?;
        Ok(count * size / 2)
    }

    fn draw_fps(&mut self, x: i32, y: i32) {
        self.inner.lock().commands.push(FrameCommand::DrawFPS { x, y });
    }

    fn load_image(&mut self, _path: &str) -> Result<u64, GraphicsError> {
        Err(GraphicsError::Backend("录制后端不解码图像文件".to_string()))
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
        let width_usize = usize::try_from(width)
            .map_err(|_| GraphicsError::Backend("图像尺寸必须为正".to_string()))?;
        let height_usize = usize::try_from(height)
            .map_err(|_| GraphicsError::Backend("图像尺寸必须为正".to_string()))?;
        let count = width_usize
            .checked_mul(height_usize)
            .ok_or_else(|| GraphicsError::Backend("图像尺寸过大".to_string()))?;
        let mut state = self.inner.lock();
        let id = state.next_resource;
        state.next_resource += 1;
        state.images.insert(
            id,
            RecordingImage {
                width,
                height,
                pixels: vec![color; count],
            },
        );
        Ok(id)
    }

    fn unload_image(&mut self, id: u64) {
        self.inner.lock().images.remove(&id);
    }

    fn image_size(&self, id: u64) -> Result<(i32, i32), GraphicsError> {
        let state = self.inner.lock();
        let image = state.images.get(&id).ok_or(GraphicsError::InvalidResource)?;
        Ok((image.width, image.height))
    }

    fn image_color(&self, id: u64, x: i32, y: i32) -> Result<Color, GraphicsError> {
        let state = self.inner.lock();
        let image = state.images.get(&id).ok_or(GraphicsError::InvalidResource)?;
        image
            .pixels
            .get(image_index(image, x, y)?)
            .copied()
            .ok_or(GraphicsError::PixelOutOfBounds)
    }

    fn set_image_color(
        &mut self,
        id: u64,
        x: i32,
        y: i32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        let image = state
            .images
            .get_mut(&id)
            .ok_or(GraphicsError::InvalidResource)?;
        let index = image_index(image, x, y)?;
        image.pixels[index] = color;
        Ok(())
    }

    fn create_texture(&mut self, image_id: u64) -> Result<u64, GraphicsError> {
        let mut state = self.inner.lock();
        let image = state
            .images
            .get(&image_id)
            .ok_or(GraphicsError::InvalidResource)?;
        let size = (image.width, image.height);
        let id = state.next_resource;
        state.next_resource += 1;
        state.textures.insert(id, size);
        Ok(id)
    }

    fn load_texture(&mut self, _path: &str) -> Result<u64, GraphicsError> {
        let mut state = self.inner.lock();
        let id = state.next_resource;
        state.next_resource += 1;
        state.textures.insert(id, (0, 0));
        Ok(id)
    }

    fn unload_texture(&mut self, id: u64) {
        self.inner.lock().textures.remove(&id);
    }

    fn texture_size(&self, id: u64) -> Result<(i32, i32), GraphicsError> {
        self.inner
            .lock()
            .textures
            .get(&id)
            .copied()
            .ok_or(GraphicsError::InvalidResource)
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
        let mut state = self.inner.lock();
        if !state.textures.contains_key(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        state.commands.push(FrameCommand::DrawTextureRegion {
            id,
            source,
            dest,
            origin,
            rotation,
            color,
        });
        Ok(())
    }

    fn set_texture_filter(
        &mut self,
        id: u64,
        filter: TextureFilter,
    ) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.textures.contains_key(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        state
            .commands
            .push(FrameCommand::SetTextureFilter { id, filter });
        Ok(())
    }

    fn set_texture_wrap(&mut self, id: u64, wrap: TextureWrap) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.textures.contains_key(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        state.commands.push(FrameCommand::SetTextureWrap { id, wrap });
        Ok(())
    }

    fn gen_texture_mipmaps(&mut self, id: u64) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.textures.contains_key(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        state.commands.push(FrameCommand::GenerateTextureMipmaps { id });
        Ok(())
    }

    fn load_render_texture(&mut self, width: i32, height: i32) -> Result<u64, GraphicsError> {
        if width <= 0 || height <= 0 {
            return Err(GraphicsError::Backend("渲染纹理尺寸必须为正".to_string()));
        }
        let mut state = self.inner.lock();
        let id = state.next_resource;
        state.next_resource += 1;
        state.render_textures.insert(id, (width, height));
        Ok(id)
    }

    fn unload_render_texture(&mut self, id: u64) {
        self.inner.lock().render_textures.remove(&id);
    }

    fn begin_render_texture(&mut self, id: u64) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.render_textures.contains_key(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        state.commands.push(FrameCommand::BeginRenderTexture { id });
        Ok(())
    }

    fn end_render_texture(&mut self) {
        self.inner.lock().commands.push(FrameCommand::EndRenderTexture);
    }

    fn draw_render_texture(
        &mut self,
        id: u64,
        position: Vector2,
        color: Color,
    ) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.render_textures.contains_key(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        state.commands.push(FrameCommand::DrawRenderTexture {
            id,
            position,
            color,
        });
        Ok(())
    }

    fn set_render_texture_filter(
        &mut self,
        id: u64,
        filter: TextureFilter,
    ) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.render_textures.contains_key(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        state
            .commands
            .push(FrameCommand::SetRenderTextureFilter { id, filter });
        Ok(())
    }

    fn load_shader(
        &mut self,
        _vertex_path: Option<&str>,
        _fragment_path: &str,
    ) -> Result<u64, GraphicsError> {
        let mut state = self.inner.lock();
        let id = state.next_resource;
        state.next_resource += 1;
        state.shaders.insert(id);
        Ok(id)
    }

    fn unload_shader(&mut self, id: u64) {
        self.inner.lock().shaders.remove(&id);
    }

    fn set_shader_value(
        &mut self,
        id: u64,
        name: &str,
        value: ShaderValue,
    ) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.shaders.contains(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        state.commands.push(FrameCommand::SetShaderValue {
            id,
            name: name.to_string(),
            value,
        });
        Ok(())
    }

    fn begin_shader_mode(&mut self, id: u64) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.shaders.contains(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        state.commands.push(FrameCommand::BeginShader { id });
        Ok(())
    }

    fn end_shader_mode(&mut self) {
        self.inner.lock().commands.push(FrameCommand::EndShader);
    }

    fn capture_screen(&mut self) -> Result<u64, GraphicsError> {
        let mut state = self.inner.lock();
        if !state.frame_open {
            return Err(GraphicsError::FrameNotOpen);
        }
        let (width, height) = state.screen;
        if width <= 0 || height <= 0 {
            return Err(GraphicsError::Backend("截取屏幕失败".to_string()));
        }
        let width_usize = usize::try_from(width)
            .map_err(|_| GraphicsError::Backend("截取屏幕失败".to_string()))?;
        let height_usize = usize::try_from(height)
            .map_err(|_| GraphicsError::Backend("截取屏幕失败".to_string()))?;
        let count = width_usize
            .checked_mul(height_usize)
            .ok_or_else(|| GraphicsError::Backend("截取屏幕失败".to_string()))?;
        let color = state
            .commands
            .iter()
            .rev()
            .find_map(|command| match command {
                FrameCommand::Clear(color) => Some(*color),
                _ => None,
            })
            .unwrap_or(Color {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            });
        let id = state.next_resource;
        state.next_resource += 1;
        state.images.insert(
            id,
            RecordingImage {
                width,
                height,
                pixels: vec![color; count],
            },
        );
        Ok(id)
    }

    fn export_image(&mut self, id: u64, path: &str) -> Result<(), GraphicsError> {
        let mut state = self.inner.lock();
        if !state.images.contains_key(&id) {
            return Err(GraphicsError::InvalidResource);
        }
        if path.is_empty() {
            return Err(GraphicsError::Backend("导出路径不能为空".to_string()));
        }
        state.exports.push(path.to_string());
        Ok(())
    }

    fn key_state(&self, key: Key) -> InputState {
        self.inner
            .lock()
            .keys
            .get(&key)
            .copied()
            .unwrap_or(InputState::UP)
    }

    fn mouse_button_state(&self, button: MouseButton) -> InputState {
        self.inner
            .lock()
            .buttons
            .get(&button)
            .copied()
            .unwrap_or(InputState::UP)
    }

    fn mouse_position(&self) -> Vector2 {
        self.inner.lock().mouse_position
    }

    fn mouse_delta(&self) -> Vector2 {
        self.inner.lock().mouse_delta
    }

    fn mouse_wheel(&self) -> f32 {
        self.inner.lock().mouse_wheel
    }

    fn char_pressed(&mut self) -> Option<char> {
        let mut state = self.inner.lock();
        if state.chars.is_empty() {
            None
        } else {
            Some(state.chars.remove(0))
        }
    }

    fn key_pressed(&mut self) -> Option<Key> {
        let mut state = self.inner.lock();
        if state.key_queue.is_empty() {
            None
        } else {
            Some(state.key_queue.remove(0))
        }
    }

    fn set_mouse_cursor(&mut self, cursor: MouseCursor) {
        self.inner.lock().cursor = cursor;
    }

    fn begin_scissor(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.inner.lock().commands.push(FrameCommand::BeginScissor {
            x,
            y,
            width,
            height,
        });
    }

    fn end_scissor(&mut self) {
        self.inner.lock().commands.push(FrameCommand::EndScissor);
    }
}

/// 图像像素下标; 坐标越界时返回错误.
fn image_index(image: &RecordingImage, x: i32, y: i32) -> Result<usize, GraphicsError> {
    if x < 0 || x >= image.width || y < 0 || y >= image.height {
        return Err(GraphicsError::PixelOutOfBounds);
    }
    let x = usize::try_from(x).map_err(|_| GraphicsError::PixelOutOfBounds)?;
    let y = usize::try_from(y).map_err(|_| GraphicsError::PixelOutOfBounds)?;
    let width = usize::try_from(image.width).map_err(|_| GraphicsError::PixelOutOfBounds)?;
    Ok(y * width + x)
}
