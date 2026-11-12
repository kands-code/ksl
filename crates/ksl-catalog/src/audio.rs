//! 音频能力的内置函数元数据.
//!
//! 设备, 声音, 音乐与原始音频流都经音频服务调用后端.
//! 音频能力未启用时, 这些名字不进入语言表面.

use ksl_base::name::Name;
use ksl_base::types::Type;

use crate::data::BuiltinVariant;
use crate::macros::capability_builtins;

/// 音频能力的不透明类型名.
pub const OPAQUE_TYPE_NAMES: &[&str] = &["Sound", "Music", "AudioStream"];

/// 音频操作失败.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    /// 音频设备尚未初始化.
    NotInitialized,
    /// 音频设备已经初始化.
    AlreadyInitialized,
    /// 资源句柄无效或已卸载.
    InvalidResource,
    /// 参数不合法.
    InvalidArgument(String),
    /// 后端失败说明.
    Backend(String),
}

impl AudioError {
    /// 变体名.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::NotInitialized => "NotInitialized",
            Self::AlreadyInitialized => "AlreadyInitialized",
            Self::InvalidResource => "InvalidResource",
            Self::InvalidArgument(_) => "InvalidArgument",
            Self::Backend(_) => "Backend",
        }
    }
}

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInitialized => f.write_str("音频设备尚未初始化"),
            Self::AlreadyInitialized => f.write_str("音频设备已经初始化"),
            Self::InvalidResource => f.write_str("音频资源句柄无效或已卸载"),
            Self::InvalidArgument(message) | Self::Backend(message) => f.write_str(message),
        }
    }
}

/// `AudioError` 的 Data 变体.
#[must_use]
pub fn audio_error_variants() -> Vec<BuiltinVariant> {
    vec![
        BuiltinVariant {
            name: "NotInitialized",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "AlreadyInitialized",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "InvalidResource",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "InvalidArgument",
            fields: vec![Type::Str],
        },
        BuiltinVariant {
            name: "Backend",
            fields: vec![Type::Str],
        },
    ]
}

use Type::{Bool as B, F32, I32, Nil as N, Str as S, U32};

capability_builtins! {
    AudioBuiltinId,
    "音频内置函数编号",
    pure {}
    effect {
        InitAudioDevice: fun(vec![], Type::result(N, audio_error())),
        CloseAudioDevice: fun(vec![], N),
        IsAudioDeviceReady: fun(vec![], B),
        SetMasterVolume: fun(vec![F32], N),
        SetAudioStreamBufferSizeDefault: fun(vec![I32], N),

        LoadSound: fun(vec![S], Type::result(sound(), audio_error())),
        UnloadSound: fun(vec![sound()], N),
        PlaySound: fun(vec![sound()], N),
        StopSound: fun(vec![sound()], N),
        PauseSound: fun(vec![sound()], N),
        ResumeSound: fun(vec![sound()], N),
        IsSoundPlaying: fun(vec![sound()], B),
        SetSoundVolume: fun(vec![sound(), F32], N),
        SetSoundPitch: fun(vec![sound(), F32], N),
        SetSoundPan: fun(vec![sound(), F32], N),

        LoadMusic: fun(vec![S], Type::result(music(), audio_error())),
        UnloadMusic: fun(vec![music()], N),
        PlayMusic: fun(vec![music()], N),
        StopMusic: fun(vec![music()], N),
        PauseMusic: fun(vec![music()], N),
        ResumeMusic: fun(vec![music()], N),
        IsMusicPlaying: fun(vec![music()], B),
        SetMusicVolume: fun(vec![music(), F32], N),
        SetMusicPitch: fun(vec![music(), F32], N),
        SetMusicPan: fun(vec![music(), F32], N),
        GetMusicTimeLength: fun(vec![music()], F32),
        GetMusicTimePlayed: fun(vec![music()], F32),
        SeekMusic: fun(vec![music(), F32], N),

        LoadAudioStream: fun(vec![U32, U32], Type::result(audio_stream(), audio_error())),
        UnloadAudioStream: fun(vec![audio_stream()], N),
        IsAudioStreamProcessed: fun(vec![audio_stream()], B),
        UpdateAudioStream: fun(vec![audio_stream(), Type::list(F32)], N),
        PlayAudioStream: fun(vec![audio_stream()], N),
        StopAudioStream: fun(vec![audio_stream()], N),
        PauseAudioStream: fun(vec![audio_stream()], N),
        ResumeAudioStream: fun(vec![audio_stream()], N),
        IsAudioStreamPlaying: fun(vec![audio_stream()], B),
        SetAudioStreamVolume: fun(vec![audio_stream(), F32], N),
        SetAudioStreamPitch: fun(vec![audio_stream(), F32], N),
        SetAudioStreamPan: fun(vec![audio_stream(), F32], N),
    }
}

/// 函数签名构造.
fn fun(params: Vec<Type>, ret: Type) -> Type {
    Type::function(params, ret)
}

/// 音频 Data 类型.
fn data(name: &str) -> Type {
    Type::data(Name::new(name))
}

fn audio_error() -> Type {
    data("AudioError")
}

fn sound() -> Type {
    Type::opaque(Name::new("Sound"))
}

fn music() -> Type {
    Type::opaque(Name::new("Music"))
}

fn audio_stream() -> Type {
    Type::opaque(Name::new("AudioStream"))
}
