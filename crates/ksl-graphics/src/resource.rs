//! 图形资源句柄.
//!
//! 句柄只保存后端分配的编号; 卸载由显式函数或关闭窗口完成.
//! `Drop` 不访问后端, 避免在资源释放线程触碰图形上下文.

use ksl_value::value::NativeOpaque;

/// 图像句柄.
#[derive(Debug, Clone, Copy)]
pub struct ImageHandle {
    id: u64,
}

impl ImageHandle {
    /// 以资源编号建立句柄.
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self { id }
    }

    /// 资源编号.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.id
    }
}

impl NativeOpaque for ImageHandle {
    fn type_name(&self) -> &'static str {
        "Image"
    }
}

/// 着色器句柄.
#[derive(Debug, Clone, Copy)]
pub struct ShaderHandle {
    id: u64,
}

impl ShaderHandle {
    /// 以资源编号建立句柄.
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self { id }
    }

    /// 资源编号.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.id
    }
}

impl NativeOpaque for ShaderHandle {
    fn type_name(&self) -> &'static str {
        "Shader"
    }
}

/// 纹理句柄.
#[derive(Debug, Clone, Copy)]
pub struct TextureHandle {
    id: u64,
}

impl TextureHandle {
    /// 以资源编号建立句柄.
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self { id }
    }

    /// 资源编号.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.id
    }
}

impl NativeOpaque for TextureHandle {
    fn type_name(&self) -> &'static str {
        "Texture"
    }
}

/// 渲染纹理句柄.
#[derive(Debug, Clone, Copy)]
pub struct RenderTextureHandle {
    id: u64,
}

impl RenderTextureHandle {
    /// 以资源编号建立句柄.
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self { id }
    }

    /// 资源编号.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.id
    }
}

impl NativeOpaque for RenderTextureHandle {
    fn type_name(&self) -> &'static str {
        "RenderTexture"
    }
}
