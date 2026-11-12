//! ksl 音频能力.
//!
//! 本层提供音频服务, 内置函数实现与 miniaudio 后端.
//! 设备, 声音, 音乐与原始音频流经音频服务调用后端.

use ksl_base::source::Span;
use ksl_catalog::audio::AudioBuiltinId;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::Value;

mod effect;
mod resource;

mod backend;
pub mod service;

pub use resource::{AudioStreamHandle, MusicHandle, SoundHandle};
pub use service::AudioService;

/// 音频内置函数是否为纯函数; 当前音频能力没有纯函数.
#[must_use]
pub fn pure(id: AudioBuiltinId) -> bool {
    ksl_catalog::audio::is_pure(id)
}

/// 调用音频内置函数; 音频函数都需要音频服务.
///
/// # Errors
///
/// 音频服务缺失或服务拒绝时返回运行时错误.
pub fn call(
    id: AudioBuiltinId,
    service: Option<&AudioService>,
    args: &[Value],
    span: Option<Span>,
) -> Result<Value, Error> {
    effect::call(id, service, args, span)
}
