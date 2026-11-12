//! 图形后端接口.
//!
//! 后端在一次调度线程内调用; 窗口与帧状态由服务层检查.
//! 接口只在能力 crate 内使用, 生产后端与测试录制后端都实现它.

use ksl_catalog::graphics::{
    GraphicsError, Key, MouseButton, MouseCursor, TextureFilter, TextureWrap, WindowOption,
};

use crate::value::{Color, Rectangle, ShaderValue, Vector2};

#[cfg(feature = "raylib")]
pub(crate) mod raylib;
#[cfg(any(test, feature = "testing"))]
pub(crate) mod recording;

/// 窗口创建配置.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowConfig {
    /// 逻辑宽度.
    pub width: i32,
    /// 逻辑高度.
    pub height: i32,
    /// 窗口标题.
    pub title: String,
    /// 创建选项.
    pub options: Vec<WindowOption>,
}

/// 按键或鼠标按钮状态.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools)]
pub(crate) struct InputState {
    /// 本帧刚按下.
    pub pressed: bool,
    /// 当前按住.
    pub down: bool,
    /// 本帧刚松开.
    pub released: bool,
    /// 当前未按住.
    pub up: bool,
}

impl InputState {
    /// 未按住, 本帧无变化.
    #[cfg(any(test, feature = "testing"))]
    pub(crate) const UP: Self = Self {
        pressed: false,
        down: false,
        released: false,
        up: true,
    };
}

/// 帧内绘制命令; 只在录制后端中记录.
#[cfg(any(test, feature = "testing"))]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FrameCommand {
    /// 清屏.
    Clear(Color),
    /// 线段.
    Line {
        start: Vector2,
        end: Vector2,
        thickness: f32,
        color: Color,
    },
    /// 矩形.
    Rectangle { rect: Rectangle, color: Color },
    /// 矩形边框.
    RectangleLines {
        rect: Rectangle,
        thickness: f32,
        color: Color,
    },
    /// 旋转矩形.
    RectangleRotated {
        rect: Rectangle,
        origin: Vector2,
        rotation: f32,
        color: Color,
    },
    /// 填充圆.
    Circle {
        center: Vector2,
        radius: f32,
        color: Color,
    },
    /// 圆边框.
    CircleLines {
        center: Vector2,
        radius: f32,
        color: Color,
    },
    /// 填充三角形.
    Triangle {
        a: Vector2,
        b: Vector2,
        c: Vector2,
        color: Color,
    },
    /// 三角形边框.
    TriangleLines {
        a: Vector2,
        b: Vector2,
        c: Vector2,
        thickness: f32,
        color: Color,
    },
    /// 默认字体文本.
    Text {
        text: String,
        x: i32,
        y: i32,
        size: i32,
        color: Color,
    },
    /// 默认字体 FPS.
    DrawFPS { x: i32, y: i32 },
    /// 绘制纹理区域.
    DrawTextureRegion {
        id: u64,
        source: Rectangle,
        dest: Rectangle,
        origin: Vector2,
        rotation: f32,
        color: Color,
    },
    /// 设置纹理过滤.
    SetTextureFilter { id: u64, filter: TextureFilter },
    /// 设置纹理环绕.
    SetTextureWrap { id: u64, wrap: TextureWrap },
    /// 生成纹理 mipmap.
    GenerateTextureMipmaps { id: u64 },
    /// 进入渲染纹理.
    BeginRenderTexture { id: u64 },
    /// 退出渲染纹理.
    EndRenderTexture,
    /// 绘制渲染纹理.
    DrawRenderTexture {
        id: u64,
        position: Vector2,
        color: Color,
    },
    /// 设置渲染纹理过滤.
    SetRenderTextureFilter { id: u64, filter: TextureFilter },
    /// 进入着色器模式.
    BeginShader { id: u64 },
    /// 退出着色器模式.
    EndShader,
    /// 设置着色器 uniform.
    SetShaderValue {
        id: u64,
        name: String,
        value: ShaderValue,
    },
    /// 进入矩形裁剪.
    BeginScissor {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    /// 退出矩形裁剪.
    EndScissor,
}

/// 图形后端.
pub(crate) trait GraphicsBackend: Send {
    /// 创建窗口.
    ///
    /// # Errors
    ///
    /// 窗口已打开或后端拒绝创建时返回错误.
    fn open_window(&mut self, config: &WindowConfig) -> Result<(), GraphicsError>;

    /// 关闭窗口.
    fn close_window(&mut self);

    /// 用户是否请求关闭窗口.
    fn window_should_close(&self) -> bool;

    /// 设置目标帧率.
    fn set_target_fps(&mut self, fps: i32);

    /// 上一帧的秒数.
    fn frame_time(&self) -> f32;

    /// 逻辑屏幕尺寸.
    fn screen_size(&self) -> (i32, i32);

    /// 开始一帧.
    ///
    /// # Errors
    ///
    /// 上一帧尚未结束时返回错误.
    fn begin_frame(&mut self) -> Result<(), GraphicsError>;

    /// 结束一帧.
    ///
    /// # Errors
    ///
    /// 当前没有打开的帧时返回错误.
    fn end_frame(&mut self) -> Result<(), GraphicsError>;

    /// 清屏.
    ///
    /// # Errors
    ///
    /// 当前没有打开的帧时返回错误.
    fn clear_background(&mut self, color: Color) -> Result<(), GraphicsError>;

    /// 画线.
    fn draw_line(&mut self, start: Vector2, end: Vector2, thickness: f32, color: Color);

    /// 画矩形.
    fn draw_rectangle(&mut self, rect: Rectangle, color: Color);

    /// 画矩形边框.
    fn draw_rectangle_lines(&mut self, rect: Rectangle, thickness: f32, color: Color);

    /// 画旋转矩形; `rotation` 为弧度.
    fn draw_rectangle_rotated(
        &mut self,
        rect: Rectangle,
        origin: Vector2,
        rotation: f32,
        color: Color,
    );

    /// 画填充圆.
    fn draw_circle(&mut self, center: Vector2, radius: f32, color: Color);

    /// 画圆边框.
    fn draw_circle_lines(&mut self, center: Vector2, radius: f32, color: Color);

    /// 画填充三角形.
    fn draw_triangle(&mut self, a: Vector2, b: Vector2, c: Vector2, color: Color);

    /// 画三角形边框.
    fn draw_triangle_lines(
        &mut self,
        a: Vector2,
        b: Vector2,
        c: Vector2,
        thickness: f32,
        color: Color,
    );

    /// 画默认字体文本.
    fn draw_text(&mut self, text: &str, x: i32, y: i32, size: i32, color: Color);

    /// 默认字体的文本宽度.
    ///
    /// # Errors
    ///
    /// 文本包含 NUL 或后端失败时返回错误.
    fn measure_text(&self, text: &str, size: i32) -> Result<i32, GraphicsError>;

    /// 画默认字体 FPS.
    fn draw_fps(&mut self, x: i32, y: i32);

    /// 从文件加载图像.
    ///
    /// # Errors
    ///
    /// 文件缺失, 解码失败或后端不可用时返回错误.
    fn load_image(&mut self, path: &str) -> Result<u64, GraphicsError>;

    /// 创建单色图像.
    ///
    /// # Errors
    ///
    /// 尺寸非法或后端不可用时返回错误.
    fn create_image(
        &mut self,
        width: i32,
        height: i32,
        color: Color,
    ) -> Result<u64, GraphicsError>;

    /// 卸载图像; 未知编号时无操作.
    fn unload_image(&mut self, id: u64);

    /// 图像尺寸.
    ///
    /// # Errors
    ///
    /// 图像编号未知或已卸载时返回错误.
    fn image_size(&self, id: u64) -> Result<(i32, i32), GraphicsError>;

    /// 读取图像像素.
    ///
    /// # Errors
    ///
    /// 图像编号未知, 已卸载或坐标越界时返回错误.
    fn image_color(&self, id: u64, x: i32, y: i32) -> Result<Color, GraphicsError>;

    /// 写入图像像素.
    ///
    /// # Errors
    ///
    /// 图像编号未知, 已卸载或坐标越界时返回错误.
    fn set_image_color(
        &mut self,
        id: u64,
        x: i32,
        y: i32,
        color: Color,
    ) -> Result<(), GraphicsError>;

    /// 从图像创建纹理.
    ///
    /// # Errors
    ///
    /// 图像编号未知, 已卸载或后端不可用时返回错误.
    fn create_texture(&mut self, image_id: u64) -> Result<u64, GraphicsError>;

    /// 从文件加载纹理.
    ///
    /// # Errors
    ///
    /// 文件缺失, 解码失败或后端不可用时返回错误.
    fn load_texture(&mut self, path: &str) -> Result<u64, GraphicsError>;

    /// 卸载纹理; 未知编号时无操作.
    fn unload_texture(&mut self, id: u64);

    /// 纹理尺寸.
    ///
    /// # Errors
    ///
    /// 纹理编号未知或已卸载时返回错误.
    fn texture_size(&self, id: u64) -> Result<(i32, i32), GraphicsError>;

    /// 绘制纹理区域.
    ///
    /// # Errors
    ///
    /// 纹理编号未知或已卸载时返回错误.
    fn draw_texture_region(
        &mut self,
        id: u64,
        source: Rectangle,
        dest: Rectangle,
        origin: Vector2,
        rotation: f32,
        color: Color,
    ) -> Result<(), GraphicsError>;

    /// 设置纹理过滤.
    ///
    /// # Errors
    ///
    /// 纹理编号未知或已卸载时返回错误.
    fn set_texture_filter(
        &mut self,
        id: u64,
        filter: TextureFilter,
    ) -> Result<(), GraphicsError>;

    /// 设置纹理环绕.
    ///
    /// # Errors
    ///
    /// 纹理编号未知或已卸载时返回错误.
    fn set_texture_wrap(&mut self, id: u64, wrap: TextureWrap) -> Result<(), GraphicsError>;

    /// 生成纹理 mipmap.
    ///
    /// # Errors
    ///
    /// 纹理编号未知或已卸载时返回错误.
    fn gen_texture_mipmaps(&mut self, id: u64) -> Result<(), GraphicsError>;

    /// 创建渲染纹理.
    ///
    /// # Errors
    ///
    /// 尺寸非法或后端不可用时返回错误.
    fn load_render_texture(&mut self, width: i32, height: i32) -> Result<u64, GraphicsError>;

    /// 卸载渲染纹理; 未知编号时无操作.
    fn unload_render_texture(&mut self, id: u64);

    /// 进入渲染纹理.
    ///
    /// # Errors
    ///
    /// 渲染纹理编号未知或已卸载时返回错误.
    fn begin_render_texture(&mut self, id: u64) -> Result<(), GraphicsError>;

    /// 退出渲染纹理.
    fn end_render_texture(&mut self);

    /// 绘制渲染纹理.
    ///
    /// # Errors
    ///
    /// 渲染纹理编号未知或已卸载时返回错误.
    fn draw_render_texture(
        &mut self,
        id: u64,
        position: Vector2,
        color: Color,
    ) -> Result<(), GraphicsError>;

    /// 设置渲染纹理过滤.
    ///
    /// # Errors
    ///
    /// 渲染纹理编号未知或已卸载时返回错误.
    fn set_render_texture_filter(
        &mut self,
        id: u64,
        filter: TextureFilter,
    ) -> Result<(), GraphicsError>;

    /// 加载着色器.
    ///
    /// # Errors
    ///
    /// 文件缺失, 编译失败或后端不可用时返回错误.
    fn load_shader(
        &mut self,
        vertex_path: Option<&str>,
        fragment_path: &str,
    ) -> Result<u64, GraphicsError>;

    /// 卸载着色器; 未知编号时无操作.
    fn unload_shader(&mut self, id: u64);

    /// 设置着色器 uniform.
    ///
    /// # Errors
    ///
    /// 着色器编号无效或 uniform 不存在时返回错误.
    fn set_shader_value(
        &mut self,
        id: u64,
        name: &str,
        value: ShaderValue,
    ) -> Result<(), GraphicsError>;

    /// 进入着色器模式.
    ///
    /// # Errors
    ///
    /// 着色器编号无效时返回错误.
    fn begin_shader_mode(&mut self, id: u64) -> Result<(), GraphicsError>;

    /// 退出着色器模式.
    fn end_shader_mode(&mut self);

    /// 截取当前帧缓冲, 返回新图像编号.
    ///
    /// # Errors
    ///
    /// 后端无法读取帧缓冲时返回错误.
    fn capture_screen(&mut self) -> Result<u64, GraphicsError>;

    /// 把图像导出到文件; 格式由扩展名决定.
    ///
    /// # Errors
    ///
    /// 图像编号无效, 格式不支持或写入失败时返回错误.
    fn export_image(&mut self, id: u64, path: &str) -> Result<(), GraphicsError>;

    /// 按键状态.
    fn key_state(&self, key: Key) -> InputState;

    /// 鼠标按钮状态.
    fn mouse_button_state(&self, button: MouseButton) -> InputState;

    /// 鼠标位置.
    fn mouse_position(&self) -> Vector2;

    /// 本帧鼠标位移.
    fn mouse_delta(&self) -> Vector2;

    /// 本帧鼠标滚轮位移.
    fn mouse_wheel(&self) -> f32;

    /// 从字符输入队列取一个字符.
    fn char_pressed(&mut self) -> Option<char>;

    /// 从按键输入队列取一个按键.
    fn key_pressed(&mut self) -> Option<Key>;

    /// 设置鼠标光标外观.
    fn set_mouse_cursor(&mut self, cursor: MouseCursor);

    /// 设置矩形裁剪区域.
    fn begin_scissor(&mut self, x: i32, y: i32, width: i32, height: i32);

    /// 取消矩形裁剪.
    fn end_scissor(&mut self);
}
