//! 图形服务: 窗口生命周期, 帧边界与任务归属.
//!
//! 同一时刻只有一个活动窗口, 图形上下文绑定创建窗口的任务.
//! 窗口打开后, 其他任务的图形操作返回 `WrongTask`; 再次打开返回 `AlreadyInitialized`.

use ksl_catalog::graphics::{
    GraphicsError, Key, MouseButton, MouseCursor, TextureFilter, TextureWrap,
};
use parking_lot::Mutex;

use crate::backend::{GraphicsBackend, InputState, WindowConfig};
use crate::value::{Color, Rectangle, ShaderValue, Vector2};

/// 服务层状态.
#[derive(Debug, Default)]
struct ServiceState {
    open: bool,
    owner: Option<u64>,
    frame_open: bool,
}

/// 图形服务.
pub struct GraphicsService {
    backend: Mutex<Box<dyn GraphicsBackend>>,
    state: Mutex<ServiceState>,
}

impl GraphicsService {
    #[cfg(any(feature = "raylib", test, feature = "testing"))]
    fn with_backend(backend: Box<dyn GraphicsBackend>) -> Self {
        Self {
            backend: Mutex::new(backend),
            state: Mutex::new(ServiceState::default()),
        }
    }

    /// 以 raylib 后端建立服务.
    #[cfg(feature = "raylib")]
    #[must_use]
    pub fn raylib() -> Self {
        Self::with_backend(Box::new(crate::backend::raylib::RaylibBackend::new()))
    }

    /// 以录制后端建立服务; 供无显示环境的测试使用.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn recording() -> Self {
        Self::with_backend(Box::new(crate::backend::recording::RecordingBackend::new()))
    }

    /// 创建窗口并绑定任务.
    ///
    /// # Errors
    ///
    /// 窗口已打开或后端拒绝创建时返回对应错误.
    pub(crate) fn open_window(
        &self,
        task: u64,
        config: &WindowConfig,
    ) -> Result<(), GraphicsError> {
        let mut state = self.state.lock();
        if state.open {
            return Err(GraphicsError::AlreadyInitialized);
        }
        self.backend.lock().open_window(config)?;
        state.open = true;
        state.owner = Some(task);
        state.frame_open = false;
        Ok(())
    }

    /// 关闭窗口; 未打开时无操作.
    ///
    /// # Errors
    ///
    /// 调用任务不是窗口所有者时返回 `WrongTask`.
    pub(crate) fn close_window(&self, task: u64) -> Result<(), GraphicsError> {
        let mut state = self.state.lock();
        if !state.open {
            return Ok(());
        }
        if state.owner != Some(task) {
            return Err(GraphicsError::WrongTask);
        }
        self.backend.lock().close_window();
        *state = ServiceState::default();
        Ok(())
    }

    /// 由宿主关闭窗口, 不检查任务归属.
    pub fn force_close(&self) {
        let mut state = self.state.lock();
        if state.open {
            self.backend.lock().close_window();
            *state = ServiceState::default();
        }
    }

    /// 用户是否请求关闭窗口; 窗口未打开时返回 true.
    ///
    /// # Errors
    ///
    /// 窗口属于其他任务时返回 `WrongTask`.
    pub(crate) fn window_should_close(&self, task: u64) -> Result<bool, GraphicsError> {
        let state = self.state.lock();
        if !state.open {
            return Ok(true);
        }
        if state.owner != Some(task) {
            return Err(GraphicsError::WrongTask);
        }
        drop(state);
        Ok(self.backend.lock().window_should_close())
    }

    /// 设置目标帧率.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn set_target_fps(&self, task: u64, fps: i32) -> Result<(), GraphicsError> {
        self.ensure_open(task)?;
        self.backend.lock().set_target_fps(fps);
        Ok(())
    }

    /// 上一帧的秒数.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn frame_time(&self, task: u64) -> Result<f32, GraphicsError> {
        self.ensure_open(task)?;
        Ok(self.backend.lock().frame_time())
    }

    /// 逻辑屏幕尺寸.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn screen_size(&self, task: u64) -> Result<(i32, i32), GraphicsError> {
        self.ensure_open(task)?;
        Ok(self.backend.lock().screen_size())
    }

    /// 开始一帧.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或上一帧尚未结束时返回错误.
    pub(crate) fn begin_frame(&self, task: u64) -> Result<(), GraphicsError> {
        self.ensure_open(task)?;
        let mut state = self.state.lock();
        if state.frame_open {
            return Err(GraphicsError::FrameAlreadyOpen);
        }
        self.backend.lock().begin_frame()?;
        state.frame_open = true;
        Ok(())
    }

    /// 结束一帧.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn end_frame(&self, task: u64) -> Result<(), GraphicsError> {
        self.ensure_open(task)?;
        let mut state = self.state.lock();
        if !state.frame_open {
            return Err(GraphicsError::FrameNotOpen);
        }
        self.backend.lock().end_frame()?;
        state.frame_open = false;
        Ok(())
    }

    /// 清屏.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn clear_background(
        &self,
        task: u64,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.ensure_frame(task)?;
        self.backend.lock().clear_background(color)
    }

    /// 画线.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_line(
        &self,
        task: u64,
        start: Vector2,
        end: Vector2,
        thickness: f32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_line(start, end, thickness, color);
            Ok(())
        })
    }

    /// 画矩形.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_rectangle(
        &self,
        task: u64,
        rect: Rectangle,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_rectangle(rect, color);
            Ok(())
        })
    }

    /// 画矩形边框.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_rectangle_lines(
        &self,
        task: u64,
        rect: Rectangle,
        thickness: f32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_rectangle_lines(rect, thickness, color);
            Ok(())
        })
    }

    /// 画旋转矩形.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_rectangle_rotated(
        &self,
        task: u64,
        rect: Rectangle,
        origin: Vector2,
        rotation: f32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_rectangle_rotated(rect, origin, rotation, color);
            Ok(())
        })
    }

    /// 画填充圆.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_circle(
        &self,
        task: u64,
        center: Vector2,
        radius: f32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_circle(center, radius, color);
            Ok(())
        })
    }

    /// 画圆边框.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_circle_lines(
        &self,
        task: u64,
        center: Vector2,
        radius: f32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_circle_lines(center, radius, color);
            Ok(())
        })
    }

    /// 画填充三角形.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_triangle(
        &self,
        task: u64,
        a: Vector2,
        b: Vector2,
        c: Vector2,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_triangle(a, b, c, color);
            Ok(())
        })
    }

    /// 画三角形边框.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_triangle_lines(
        &self,
        task: u64,
        a: Vector2,
        b: Vector2,
        c: Vector2,
        thickness: f32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_triangle_lines(a, b, c, thickness, color);
            Ok(())
        })
    }

    /// 画默认字体文本.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_text(
        &self,
        task: u64,
        text: &str,
        x: i32,
        y: i32,
        size: i32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_text(text, x, y, size, color);
            Ok(())
        })
    }

    /// 默认字体的文本宽度.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或文本包含 NUL 时返回错误.
    pub(crate) fn measure_text(
        &self,
        task: u64,
        text: &str,
        size: i32,
    ) -> Result<i32, GraphicsError> {
        self.with_open(task, |backend| backend.measure_text(text, size))
    }

    /// 画默认字体 FPS.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn draw_fps(&self, task: u64, x: i32, y: i32) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_fps(x, y);
            Ok(())
        })
    }

    /// 从文件加载图像.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或后端加载失败时返回错误.
    pub(crate) fn load_image(&self, task: u64, path: &str) -> Result<u64, GraphicsError> {
        self.with_open(task, |backend| backend.load_image(path))
    }

    /// 截取当前帧缓冲, 返回新图像编号.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn capture_screen(&self, task: u64) -> Result<u64, GraphicsError> {
        self.ensure_frame(task)?;
        self.backend.lock().capture_screen()
    }

    /// 把图像导出到文件.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 图像编号无效或写入失败时返回错误.
    pub(crate) fn export_image(
        &self,
        task: u64,
        id: u64,
        path: &str,
    ) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| backend.export_image(id, path))
    }

    /// 创建单色图像.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或尺寸非法时返回错误.
    pub(crate) fn create_image(
        &self,
        task: u64,
        width: i32,
        height: i32,
        color: Color,
    ) -> Result<u64, GraphicsError> {
        self.with_open(task, |backend| backend.create_image(width, height, color))
    }

    /// 卸载图像.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn unload_image(&self, task: u64, id: u64) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| {
            backend.unload_image(id);
            Ok(())
        })
    }

    /// 图像尺寸.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或资源无效时返回错误.
    pub(crate) fn image_size(&self, task: u64, id: u64) -> Result<(i32, i32), GraphicsError> {
        self.with_open(task, |backend| backend.image_size(id))
    }

    /// 读取图像像素.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 资源无效或坐标越界时返回错误.
    pub(crate) fn image_color(
        &self,
        task: u64,
        id: u64,
        x: i32,
        y: i32,
    ) -> Result<Color, GraphicsError> {
        self.with_open(task, |backend| backend.image_color(id, x, y))
    }

    /// 写入图像像素.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 资源无效或坐标越界时返回错误.
    pub(crate) fn set_image_color(
        &self,
        task: u64,
        id: u64,
        x: i32,
        y: i32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| backend.set_image_color(id, x, y, color))
    }

    /// 从图像创建纹理.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 资源无效或后端创建失败时返回错误.
    pub(crate) fn create_texture(
        &self,
        task: u64,
        image_id: u64,
    ) -> Result<u64, GraphicsError> {
        self.with_open(task, |backend| backend.create_texture(image_id))
    }

    /// 加载纹理.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或后端加载失败时返回错误.
    pub(crate) fn load_texture(&self, task: u64, path: &str) -> Result<u64, GraphicsError> {
        self.with_open(task, |backend| backend.load_texture(path))
    }

    /// 卸载纹理.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn unload_texture(&self, task: u64, id: u64) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| {
            backend.unload_texture(id);
            Ok(())
        })
    }

    /// 纹理尺寸.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或资源无效时返回错误.
    pub(crate) fn texture_size(&self, task: u64, id: u64) -> Result<(i32, i32), GraphicsError> {
        self.with_open(task, |backend| backend.texture_size(id))
    }

    /// 按自然尺寸绘制纹理.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 当前没有打开的帧或资源无效时返回错误.
    #[expect(clippy::cast_precision_loss)]
    pub(crate) fn draw_texture(
        &self,
        task: u64,
        id: u64,
        position: Vector2,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            let (width, height) = backend.texture_size(id)?;
            let width = width as f32;
            let height = height as f32;
            backend.draw_texture_region(
                id,
                Rectangle {
                    x: 0.0,
                    y: 0.0,
                    width,
                    height,
                },
                Rectangle {
                    x: position.x,
                    y: position.y,
                    width,
                    height,
                },
                Vector2 { x: 0.0, y: 0.0 },
                0.0,
                color,
            )
        })
    }

    /// 绘制纹理区域.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 当前没有打开的帧或资源无效时返回错误.
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn draw_texture_region(
        &self,
        task: u64,
        id: u64,
        source: Rectangle,
        dest: Rectangle,
        origin: Vector2,
        rotation: f32,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.draw_texture_region(id, source, dest, origin, rotation, color)
        })
    }

    /// 设置纹理过滤.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或资源无效时返回错误.
    pub(crate) fn set_texture_filter(
        &self,
        task: u64,
        id: u64,
        filter: TextureFilter,
    ) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| backend.set_texture_filter(id, filter))
    }

    /// 设置纹理环绕.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或资源无效时返回错误.
    pub(crate) fn set_texture_wrap(
        &self,
        task: u64,
        id: u64,
        wrap: TextureWrap,
    ) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| backend.set_texture_wrap(id, wrap))
    }

    /// 生成纹理 mipmap.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或资源无效时返回错误.
    pub(crate) fn gen_texture_mipmaps(&self, task: u64, id: u64) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| backend.gen_texture_mipmaps(id))
    }

    /// 创建渲染纹理.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或后端创建失败时返回错误.
    pub(crate) fn load_render_texture(
        &self,
        task: u64,
        width: i32,
        height: i32,
    ) -> Result<u64, GraphicsError> {
        self.with_open(task, |backend| backend.load_render_texture(width, height))
    }

    /// 卸载渲染纹理.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn unload_render_texture(
        &self,
        task: u64,
        id: u64,
    ) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| {
            backend.unload_render_texture(id);
            Ok(())
        })
    }

    /// 进入渲染纹理.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 当前没有打开的帧或资源无效时返回错误.
    pub(crate) fn begin_render_texture(&self, task: u64, id: u64) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| backend.begin_render_texture(id))
    }

    /// 退出渲染纹理.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn end_render_texture(&self, task: u64) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.end_render_texture();
            Ok(())
        })
    }

    /// 绘制渲染纹理.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 当前没有打开的帧或资源无效时返回错误.
    pub(crate) fn draw_render_texture(
        &self,
        task: u64,
        id: u64,
        position: Vector2,
        color: Color,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| backend.draw_render_texture(id, position, color))
    }

    /// 设置渲染纹理过滤.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或资源无效时返回错误.
    pub(crate) fn set_render_texture_filter(
        &self,
        task: u64,
        id: u64,
        filter: TextureFilter,
    ) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| backend.set_render_texture_filter(id, filter))
    }

    /// 加载着色器.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或后端加载失败时返回错误.
    pub(crate) fn load_shader(
        &self,
        task: u64,
        vertex_path: Option<&str>,
        fragment_path: &str,
    ) -> Result<u64, GraphicsError> {
        self.with_open(task, |backend| backend.load_shader(vertex_path, fragment_path))
    }

    /// 卸载着色器.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn unload_shader(&self, task: u64, id: u64) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| {
            backend.unload_shader(id);
            Ok(())
        })
    }

    /// 设置着色器 uniform.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 资源无效或 uniform 不存在时返回错误.
    pub(crate) fn set_shader_value(
        &self,
        task: u64,
        id: u64,
        name: &str,
        value: ShaderValue,
    ) -> Result<(), GraphicsError> {
        self.with_open(task, |backend| backend.set_shader_value(id, name, value))
    }

    /// 进入着色器模式.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务, 当前没有打开的帧或资源无效时返回错误.
    pub(crate) fn begin_shader_mode(&self, task: u64, id: u64) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| backend.begin_shader_mode(id))
    }

    /// 退出着色器模式.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn end_shader_mode(&self, task: u64) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.end_shader_mode();
            Ok(())
        })
    }

    /// 按键状态.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn key_state(&self, task: u64, key: Key) -> Result<InputState, GraphicsError> {
        self.ensure_open(task)?;
        Ok(self.backend.lock().key_state(key))
    }

    /// 鼠标按钮状态.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn mouse_button_state(
        &self,
        task: u64,
        button: MouseButton,
    ) -> Result<InputState, GraphicsError> {
        self.ensure_open(task)?;
        Ok(self.backend.lock().mouse_button_state(button))
    }

    /// 鼠标位置.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn mouse_position(&self, task: u64) -> Result<Vector2, GraphicsError> {
        self.ensure_open(task)?;
        Ok(self.backend.lock().mouse_position())
    }

    /// 本帧鼠标位移.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn mouse_delta(&self, task: u64) -> Result<Vector2, GraphicsError> {
        self.ensure_open(task)?;
        Ok(self.backend.lock().mouse_delta())
    }

    /// 本帧鼠标滚轮位移.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn mouse_wheel(&self, task: u64) -> Result<f32, GraphicsError> {
        self.ensure_open(task)?;
        Ok(self.backend.lock().mouse_wheel())
    }

    /// 从字符输入队列取一个字符.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn char_pressed(&self, task: u64) -> Result<Option<char>, GraphicsError> {
        self.ensure_open(task)?;
        Ok(self.backend.lock().char_pressed())
    }

    /// 从按键输入队列取一个按键.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn key_pressed(&self, task: u64) -> Result<Option<Key>, GraphicsError> {
        self.ensure_open(task)?;
        Ok(self.backend.lock().key_pressed())
    }

    /// 设置鼠标光标外观.
    ///
    /// # Errors
    ///
    /// 窗口未打开或属于其他任务时返回错误.
    pub(crate) fn set_mouse_cursor(
        &self,
        task: u64,
        cursor: MouseCursor,
    ) -> Result<(), GraphicsError> {
        self.ensure_open(task)?;
        self.backend.lock().set_mouse_cursor(cursor);
        Ok(())
    }

    /// 设置矩形裁剪区域.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn begin_scissor(
        &self,
        task: u64,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.begin_scissor(x, y, width, height);
            Ok(())
        })
    }

    /// 取消矩形裁剪.
    ///
    /// # Errors
    ///
    /// 窗口未打开, 属于其他任务或当前没有打开的帧时返回错误.
    pub(crate) fn end_scissor(&self, task: u64) -> Result<(), GraphicsError> {
        self.with_frame(task, |backend| {
            backend.end_scissor();
            Ok(())
        })
    }

    fn with_open<T>(
        &self,
        task: u64,
        op: impl FnOnce(&mut dyn GraphicsBackend) -> Result<T, GraphicsError>,
    ) -> Result<T, GraphicsError> {
        self.ensure_open(task)?;
        let mut backend = self.backend.lock();
        op(backend.as_mut())
    }

    fn with_frame<T>(
        &self,
        task: u64,
        op: impl FnOnce(&mut dyn GraphicsBackend) -> Result<T, GraphicsError>,
    ) -> Result<T, GraphicsError> {
        self.ensure_frame(task)?;
        let mut backend = self.backend.lock();
        op(backend.as_mut())
    }

    fn ensure_open(&self, task: u64) -> Result<(), GraphicsError> {
        let state = self.state.lock();
        if !state.open {
            return Err(GraphicsError::NotInitialized);
        }
        if state.owner != Some(task) {
            return Err(GraphicsError::WrongTask);
        }
        Ok(())
    }

    fn ensure_frame(&self, task: u64) -> Result<(), GraphicsError> {
        self.ensure_open(task)?;
        if !self.state.lock().frame_open {
            return Err(GraphicsError::FrameNotOpen);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
