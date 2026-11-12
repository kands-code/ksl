//! 编译期可选能力.
//!
//! 能力集合由宿主按构建特性构造; 前端据此决定哪些内置名字与类型可见.
//! 默认集合为空, 只保留语言核心.

/// 单个可选能力.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    /// 图形能力.
    Graphics,
    /// 音频能力.
    Audio,
}

/// 宿主启用的可选能力.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Capabilities {
    graphics: bool,
    audio: bool,
}

impl Capabilities {
    /// 不启用任何可选能力.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            graphics: false,
            audio: false,
        }
    }

    /// 启用全部可选能力.
    #[must_use]
    pub const fn all() -> Self {
        Self {
            graphics: true,
            audio: true,
        }
    }

    /// 只启用图形能力.
    #[must_use]
    pub const fn graphics() -> Self {
        Self {
            graphics: true,
            audio: false,
        }
    }

    /// 只启用音频能力.
    #[must_use]
    pub const fn audio() -> Self {
        Self {
            graphics: false,
            audio: true,
        }
    }

    /// 是否启用给定能力.
    #[must_use]
    pub const fn has(self, capability: Capability) -> bool {
        match capability {
            Capability::Graphics => self.graphics,
            Capability::Audio => self.audio,
        }
    }

    /// 是否启用图形能力.
    #[must_use]
    pub const fn has_graphics(self) -> bool {
        self.graphics
    }

    /// 是否启用音频能力.
    #[must_use]
    pub const fn has_audio(self) -> bool {
        self.audio
    }

    /// 叠加图形能力.
    #[must_use]
    pub const fn with_graphics(self) -> Self {
        Self {
            graphics: true,
            ..self
        }
    }

    /// 叠加音频能力.
    #[must_use]
    pub const fn with_audio(self) -> Self {
        Self {
            audio: true,
            ..self
        }
    }
}
