//! 音频资源句柄.
//!
//! 句柄只保存后端分配的编号; 卸载由显式函数或关闭音频设备完成.
//! `Drop` 不访问后端, 避免在资源释放线程触碰音频上下文.

use ksl_value::value::NativeOpaque;

/// 声音句柄.
#[derive(Debug, Clone, Copy)]
pub struct SoundHandle {
    id: u64,
}

impl SoundHandle {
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

impl NativeOpaque for SoundHandle {
    fn type_name(&self) -> &'static str {
        "Sound"
    }
}

/// 音乐句柄.
#[derive(Debug, Clone, Copy)]
pub struct MusicHandle {
    id: u64,
}

impl MusicHandle {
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

impl NativeOpaque for MusicHandle {
    fn type_name(&self) -> &'static str {
        "Music"
    }
}

/// 原始音频流句柄.
#[derive(Debug, Clone, Copy)]
pub struct AudioStreamHandle {
    id: u64,
}

impl AudioStreamHandle {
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

impl NativeOpaque for AudioStreamHandle {
    fn type_name(&self) -> &'static str {
        "AudioStream"
    }
}
