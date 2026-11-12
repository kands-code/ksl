//! 命令行构建的可选能力与后端选择.
//!
//! 能力由 Cargo 特性决定; 图形后端为 raylib, 音频后端为 miniaudio.
//! REPL 与 `run --code` 不注入服务.

use std::sync::Arc;

use ksl_audio::AudioService;
use ksl_catalog::capability::Capabilities;
use ksl_graphics::GraphicsService;

/// 本次构建启用的能力集合.
#[must_use]
pub(crate) fn capabilities() -> Capabilities {
    let capabilities = Capabilities::none();
    #[cfg(feature = "graphics")]
    let capabilities = capabilities.with_graphics();
    #[cfg(feature = "audio")]
    let capabilities = capabilities.with_audio();
    capabilities
}

/// 文件执行使用的图形服务.
#[cfg(feature = "raylib")]
#[must_use]
#[allow(clippy::unnecessary_wraps)]
pub(crate) fn graphics_service() -> Option<Arc<GraphicsService>> {
    Some(Arc::new(GraphicsService::raylib()))
}

/// 未启用图形后端时不注入图形服务.
#[cfg(not(feature = "raylib"))]
#[must_use]
pub(crate) fn graphics_service() -> Option<Arc<GraphicsService>> {
    None
}

/// 文件执行使用的音频服务.
#[cfg(feature = "audio")]
#[must_use]
#[allow(clippy::unnecessary_wraps)]
pub(crate) fn audio_service() -> Option<Arc<AudioService>> {
    Some(Arc::new(AudioService::miniaudio()))
}

/// 未启用音频后端时不注入音频服务.
#[cfg(not(feature = "audio"))]
#[must_use]
pub(crate) fn audio_service() -> Option<Arc<AudioService>> {
    None
}
