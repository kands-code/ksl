//! 音频副作用函数.
//!
//! 设备与资源操作都经音频服务; 服务缺失表示当前上下文禁用音频.

use ksl_base::name::Name;
use ksl_base::source::Span;
use ksl_catalog::audio::{AudioBuiltinId, AudioError};
use ksl_diagnostics::error::{ErrorKind, RuntimeError as Error};
use ksl_value::args::{list_arg, str_arg, u32_arg};
use ksl_value::value::{List, Value, data_value, data_value0, result_err, result_ok};

use crate::resource::{AudioStreamHandle, MusicHandle, SoundHandle};
use crate::service::AudioService;

/// 调用音频副作用函数.
#[expect(clippy::too_many_lines)]
pub(crate) fn call(
    id: AudioBuiltinId,
    service: Option<&AudioService>,
    args: &[Value],
    span: Option<Span>,
) -> Result<Value, Error> {
    let service = || require_service(service, span);
    match id {
        AudioBuiltinId::InitAudioDevice => match service()?.init_device() {
            Ok(()) => Ok(result_ok(Value::Nil)),
            Err(error) => Ok(result_err(audio_error_value(&error))),
        },
        AudioBuiltinId::CloseAudioDevice => {
            service()?.close_device();
            Ok(Value::Nil)
        },
        AudioBuiltinId::IsAudioDeviceReady => Ok(Value::Bool(service()?.is_device_ready())),
        AudioBuiltinId::SetMasterVolume => {
            let volume = f32_arg(args, 0, "SetMasterVolume 的音量")?;
            service()?
                .set_master_volume(volume)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::SetAudioStreamBufferSizeDefault => {
            let frames = i32_arg(args, 0, "SetAudioStreamBufferSizeDefault 的帧数")?;
            service()?
                .set_stream_buffer_size_default(frames)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::LoadSound => {
            let path = str_arg(args, 0, "LoadSound 的路径")?;
            match service()?.load_sound(path) {
                Ok(id) => Ok(result_ok(Value::native_opaque(SoundHandle::new(id)))),
                Err(error) => Ok(result_err(audio_error_value(&error))),
            }
        },
        AudioBuiltinId::UnloadSound => {
            let sound = sound_arg(args, 0, "UnloadSound")?;
            service()?
                .unload_sound(sound.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::PlaySound => {
            let sound = sound_arg(args, 0, "PlaySound")?;
            service()?
                .play_sound(sound.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::StopSound => {
            let sound = sound_arg(args, 0, "StopSound")?;
            service()?
                .stop_sound(sound.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::PauseSound => {
            let sound = sound_arg(args, 0, "PauseSound")?;
            service()?
                .pause_sound(sound.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::ResumeSound => {
            let sound = sound_arg(args, 0, "ResumeSound")?;
            service()?
                .resume_sound(sound.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::IsSoundPlaying => {
            let sound = sound_arg(args, 0, "IsSoundPlaying")?;
            Ok(Value::Bool(
                service()?
                    .is_sound_playing(sound.id())
                    .map_err(|error| failed(&error, span))?,
            ))
        },
        AudioBuiltinId::SetSoundVolume => {
            let sound = sound_arg(args, 0, "SetSoundVolume")?;
            let volume = f32_arg(args, 1, "SetSoundVolume 的音量")?;
            service()?
                .set_sound_volume(sound.id(), volume)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::SetSoundPitch => {
            let sound = sound_arg(args, 0, "SetSoundPitch")?;
            let pitch = f32_arg(args, 1, "SetSoundPitch 的音高")?;
            service()?
                .set_sound_pitch(sound.id(), pitch)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::SetSoundPan => {
            let sound = sound_arg(args, 0, "SetSoundPan")?;
            let pan = f32_arg(args, 1, "SetSoundPan 的声像")?;
            service()?
                .set_sound_pan(sound.id(), pan)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::LoadMusic => {
            let path = str_arg(args, 0, "LoadMusic 的路径")?;
            match service()?.load_music(path) {
                Ok(id) => Ok(result_ok(Value::native_opaque(MusicHandle::new(id)))),
                Err(error) => Ok(result_err(audio_error_value(&error))),
            }
        },
        AudioBuiltinId::UnloadMusic => {
            let music = music_arg(args, 0, "UnloadMusic")?;
            service()?
                .unload_music(music.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::PlayMusic => {
            let music = music_arg(args, 0, "PlayMusic")?;
            service()?
                .play_music(music.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::StopMusic => {
            let music = music_arg(args, 0, "StopMusic")?;
            service()?
                .stop_music(music.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::PauseMusic => {
            let music = music_arg(args, 0, "PauseMusic")?;
            service()?
                .pause_music(music.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::ResumeMusic => {
            let music = music_arg(args, 0, "ResumeMusic")?;
            service()?
                .resume_music(music.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::IsMusicPlaying => {
            let music = music_arg(args, 0, "IsMusicPlaying")?;
            Ok(Value::Bool(
                service()?
                    .is_music_playing(music.id())
                    .map_err(|error| failed(&error, span))?,
            ))
        },
        AudioBuiltinId::SetMusicVolume => {
            let music = music_arg(args, 0, "SetMusicVolume")?;
            let volume = f32_arg(args, 1, "SetMusicVolume 的音量")?;
            service()?
                .set_music_volume(music.id(), volume)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::SetMusicPitch => {
            let music = music_arg(args, 0, "SetMusicPitch")?;
            let pitch = f32_arg(args, 1, "SetMusicPitch 的音高")?;
            service()?
                .set_music_pitch(music.id(), pitch)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::SetMusicPan => {
            let music = music_arg(args, 0, "SetMusicPan")?;
            let pan = f32_arg(args, 1, "SetMusicPan 的声像")?;
            service()?
                .set_music_pan(music.id(), pan)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::GetMusicTimeLength => {
            let music = music_arg(args, 0, "GetMusicTimeLength")?;
            Ok(Value::F32(
                service()?
                    .music_time_length(music.id())
                    .map_err(|error| failed(&error, span))?,
            ))
        },
        AudioBuiltinId::GetMusicTimePlayed => {
            let music = music_arg(args, 0, "GetMusicTimePlayed")?;
            Ok(Value::F32(
                service()?
                    .music_time_played(music.id())
                    .map_err(|error| failed(&error, span))?,
            ))
        },
        AudioBuiltinId::SeekMusic => {
            let music = music_arg(args, 0, "SeekMusic")?;
            let seconds = f32_arg(args, 1, "SeekMusic 的位置")?;
            service()?
                .seek_music(music.id(), seconds)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::LoadAudioStream => {
            let sample_rate = u32_arg(args, 0, "LoadAudioStream 的采样率")?;
            let channels = u32_arg(args, 1, "LoadAudioStream 的声道数")?;
            match service()?.load_audio_stream(sample_rate, channels) {
                Ok(id) => Ok(result_ok(Value::native_opaque(AudioStreamHandle::new(id)))),
                Err(error) => Ok(result_err(audio_error_value(&error))),
            }
        },
        AudioBuiltinId::UnloadAudioStream => {
            let stream = stream_arg(args, 0, "UnloadAudioStream")?;
            service()?
                .unload_audio_stream(stream.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::IsAudioStreamProcessed => {
            let stream = stream_arg(args, 0, "IsAudioStreamProcessed")?;
            Ok(Value::Bool(
                service()?
                    .is_audio_stream_processed(stream.id())
                    .map_err(|error| failed(&error, span))?,
            ))
        },
        AudioBuiltinId::UpdateAudioStream => {
            let stream = stream_arg(args, 0, "UpdateAudioStream")?;
            let samples = samples_arg(args, 1, "UpdateAudioStream 的样本")?;
            service()?
                .update_audio_stream(stream.id(), &samples)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::PlayAudioStream => {
            let stream = stream_arg(args, 0, "PlayAudioStream")?;
            service()?
                .play_audio_stream(stream.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::StopAudioStream => {
            let stream = stream_arg(args, 0, "StopAudioStream")?;
            service()?
                .stop_audio_stream(stream.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::PauseAudioStream => {
            let stream = stream_arg(args, 0, "PauseAudioStream")?;
            service()?
                .pause_audio_stream(stream.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::ResumeAudioStream => {
            let stream = stream_arg(args, 0, "ResumeAudioStream")?;
            service()?
                .resume_audio_stream(stream.id())
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::IsAudioStreamPlaying => {
            let stream = stream_arg(args, 0, "IsAudioStreamPlaying")?;
            Ok(Value::Bool(
                service()?
                    .is_audio_stream_playing(stream.id())
                    .map_err(|error| failed(&error, span))?,
            ))
        },
        AudioBuiltinId::SetAudioStreamVolume => {
            let stream = stream_arg(args, 0, "SetAudioStreamVolume")?;
            let volume = f32_arg(args, 1, "SetAudioStreamVolume 的音量")?;
            service()?
                .set_audio_stream_volume(stream.id(), volume)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::SetAudioStreamPitch => {
            let stream = stream_arg(args, 0, "SetAudioStreamPitch")?;
            let pitch = f32_arg(args, 1, "SetAudioStreamPitch 的音高")?;
            service()?
                .set_audio_stream_pitch(stream.id(), pitch)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
        AudioBuiltinId::SetAudioStreamPan => {
            let stream = stream_arg(args, 0, "SetAudioStreamPan")?;
            let pan = f32_arg(args, 1, "SetAudioStreamPan 的声像")?;
            service()?
                .set_audio_stream_pan(stream.id(), pan)
                .map_err(|error| failed(&error, span))?;
            Ok(Value::Nil)
        },
    }
}

fn require_service(
    service: Option<&AudioService>,
    span: Option<Span>,
) -> Result<&AudioService, Error> {
    service.ok_or_else(|| {
        Error::runtime(
            ErrorKind::AudioFailed {
                message: "当前上下文禁用音频服务".to_string(),
            },
            span,
        )
    })
}

fn failed(error: &AudioError, span: Option<Span>) -> Error {
    Error::runtime(
        ErrorKind::AudioFailed {
            message: error.to_string(),
        },
        span,
    )
}

fn sound_arg(args: &[Value], index: usize, what: &str) -> Result<SoundHandle, Error> {
    args.get(index)
        .and_then(Value::as_opaque::<SoundHandle>)
        .copied()
        .ok_or_else(|| Error::internal(format!("{what} 的 Sound 句柄无效")))
}

fn music_arg(args: &[Value], index: usize, what: &str) -> Result<MusicHandle, Error> {
    args.get(index)
        .and_then(Value::as_opaque::<MusicHandle>)
        .copied()
        .ok_or_else(|| Error::internal(format!("{what} 的 Music 句柄无效")))
}

fn stream_arg(args: &[Value], index: usize, what: &str) -> Result<AudioStreamHandle, Error> {
    args.get(index)
        .and_then(Value::as_opaque::<AudioStreamHandle>)
        .copied()
        .ok_or_else(|| Error::internal(format!("{what} 的 AudioStream 句柄无效")))
}

fn f32_arg(args: &[Value], index: usize, what: &str) -> Result<f32, Error> {
    match args.get(index) {
        Some(Value::F32(value)) => Ok(*value),
        _ => Err(Error::internal(format!("{what} 不是 f32"))),
    }
}

fn i32_arg(args: &[Value], index: usize, what: &str) -> Result<i32, Error> {
    match args.get(index) {
        Some(Value::I32(value)) => Ok(*value),
        _ => Err(Error::internal(format!("{what} 不是 i32"))),
    }
}

fn samples_arg(args: &[Value], index: usize, what: &str) -> Result<Vec<f32>, Error> {
    let list = list_arg(args, index, what)?;
    match &**list {
        List::F32(items) => Ok(items.iter().copied().collect()),
        List::Values(items) => items
            .iter()
            .map(|value| match value {
                Value::F32(sample) => Ok(*sample),
                _ => Err(Error::internal(format!("{what} 包含非 f32 元素"))),
            })
            .collect(),
        _ => Err(Error::internal(format!("{what} 不是 List[f32]"))),
    }
}

fn audio_error_value(error: &AudioError) -> Value {
    let ty = Name::new("AudioError");
    match error {
        AudioError::InvalidArgument(message) | AudioError::Backend(message) => {
            data_value(ty, Name::new(error.name()), [Value::string(message)])
        },
        other => data_value0(ty, Name::new(other.name())),
    }
}
