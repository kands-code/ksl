//! miniaudio 音频后端.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_int};
use std::ptr::NonNull;

use ksl_catalog::audio::AudioError;

use crate::backend::AudioBackend;

/// 输出采样率.
const SAMPLE_RATE: u32 = 48_000;
/// 输出声道数.
const CHANNELS: u32 = 2;
/// 设备周期帧数.
const PERIOD_FRAMES: u32 = 512;
/// 新音频流的默认子缓冲区容量.
const DEFAULT_BUFFER_FRAMES: u32 = 4096;

/// 音频流条目.
struct StreamEntry {
    stream: NonNull<ksl_miniaudio_sys::Stream>,
    channels: u32,
    capacity: u32,
}

/// miniaudio 后端.
pub(crate) struct MiniaudioBackend {
    engine: Option<NonNull<ksl_miniaudio_sys::Engine>>,
    next_resource: u64,
    sounds: HashMap<u64, NonNull<ksl_miniaudio_sys::Sound>>,
    music: HashMap<u64, NonNull<ksl_miniaudio_sys::Sound>>,
    streams: HashMap<u64, StreamEntry>,
    buffer_frames: u32,
}

// 指针只由服务层的互斥量串行访问; miniaudio 自身负责设备线程同步.
unsafe impl Send for MiniaudioBackend {}

impl MiniaudioBackend {
    /// 新建后端; 此时设备尚未初始化.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            engine: None,
            next_resource: 1,
            sounds: HashMap::new(),
            music: HashMap::new(),
            streams: HashMap::new(),
            buffer_frames: DEFAULT_BUFFER_FRAMES,
        }
    }

    fn engine(&self) -> Result<NonNull<ksl_miniaudio_sys::Engine>, AudioError> {
        self.engine.ok_or(AudioError::NotInitialized)
    }

    fn allocate(&mut self) -> u64 {
        let id = self.next_resource;
        self.next_resource += 1;
        id
    }

    fn sound(&self, id: u64) -> Result<NonNull<ksl_miniaudio_sys::Sound>, AudioError> {
        self.sounds.get(&id).copied().ok_or(AudioError::InvalidResource)
    }

    fn music(&self, id: u64) -> Result<NonNull<ksl_miniaudio_sys::Sound>, AudioError> {
        self.music.get(&id).copied().ok_or(AudioError::InvalidResource)
    }

    fn stream(&self, id: u64) -> Result<&StreamEntry, AudioError> {
        self.streams.get(&id).ok_or(AudioError::InvalidResource)
    }

    fn load(&mut self, path: &str, streaming: bool) -> Result<u64, AudioError> {
        let engine = self.engine()?;
        let path = cstring(path)?;
        let mut result = 0;
        let ptr = unsafe {
            ksl_miniaudio_sys::ksl_ma_sound_load_file(
                engine.as_ptr(),
                path.as_ptr(),
                c_int::from(streaming),
                &raw mut result,
            )
        };
        let sound = NonNull::new(ptr).ok_or_else(|| audio_error(result))?;
        let id = self.allocate();
        if streaming {
            self.music.insert(id, sound);
        } else {
            self.sounds.insert(id, sound);
        }
        Ok(id)
    }

    fn play_sound_like(
        sound: NonNull<ksl_miniaudio_sys::Sound>,
        restart: bool,
    ) -> Result<(), AudioError> {
        let ended = unsafe { ksl_miniaudio_sys::ksl_ma_sound_at_end(sound.as_ptr()) } != 0;
        if restart || ended {
            check(unsafe {
                ksl_miniaudio_sys::ksl_ma_sound_seek_seconds(sound.as_ptr(), 0.0)
            })?;
        }
        check(unsafe { ksl_miniaudio_sys::ksl_ma_sound_play(sound.as_ptr()) })
    }

    fn stop_sound_like(sound: NonNull<ksl_miniaudio_sys::Sound>) -> Result<(), AudioError> {
        check(unsafe { ksl_miniaudio_sys::ksl_ma_sound_stop(sound.as_ptr()) })?;
        check(unsafe { ksl_miniaudio_sys::ksl_ma_sound_seek_seconds(sound.as_ptr(), 0.0) })
    }

    fn pause_sound_like(sound: NonNull<ksl_miniaudio_sys::Sound>) -> Result<(), AudioError> {
        check(unsafe { ksl_miniaudio_sys::ksl_ma_sound_stop(sound.as_ptr()) })
    }

    fn resume_sound_like(sound: NonNull<ksl_miniaudio_sys::Sound>) -> Result<(), AudioError> {
        check(unsafe { ksl_miniaudio_sys::ksl_ma_sound_play(sound.as_ptr()) })
    }

    fn is_sound_like_playing(sound: NonNull<ksl_miniaudio_sys::Sound>) -> bool {
        let playing =
            unsafe { ksl_miniaudio_sys::ksl_ma_sound_is_playing(sound.as_ptr()) } != 0;
        let ended = unsafe { ksl_miniaudio_sys::ksl_ma_sound_at_end(sound.as_ptr()) } != 0;
        playing && !ended
    }

    fn set_sound_like_volume(
        sound: NonNull<ksl_miniaudio_sys::Sound>,
        volume: f32,
    ) -> Result<(), AudioError> {
        check(unsafe { ksl_miniaudio_sys::ksl_ma_sound_set_volume(sound.as_ptr(), volume) })
    }

    fn set_sound_like_pan(
        sound: NonNull<ksl_miniaudio_sys::Sound>,
        pan: f32,
    ) -> Result<(), AudioError> {
        check(unsafe { ksl_miniaudio_sys::ksl_ma_sound_set_pan(sound.as_ptr(), pan) })
    }

    fn set_sound_like_pitch(
        sound: NonNull<ksl_miniaudio_sys::Sound>,
        pitch: f32,
    ) -> Result<(), AudioError> {
        check(unsafe { ksl_miniaudio_sys::ksl_ma_sound_set_pitch(sound.as_ptr(), pitch) })
    }

    fn stream_time(result: c_int, seconds: f32) -> Result<f32, AudioError> {
        check(result).map(|()| seconds)
    }
}

impl AudioBackend for MiniaudioBackend {
    fn init_device(&mut self) -> Result<(), AudioError> {
        if self.engine.is_some() {
            return Err(AudioError::AlreadyInitialized);
        }
        let mut result = 0;
        let ptr = unsafe {
            ksl_miniaudio_sys::ksl_ma_engine_create(
                SAMPLE_RATE,
                CHANNELS,
                PERIOD_FRAMES,
                &raw mut result,
            )
        };
        let engine = NonNull::new(ptr).ok_or_else(|| audio_error(result))?;
        self.engine = Some(engine);
        Ok(())
    }

    fn close_device(&mut self) {
        for (_, sound) in self.sounds.drain() {
            unsafe { ksl_miniaudio_sys::ksl_ma_sound_destroy(sound.as_ptr()) };
        }
        for (_, music) in self.music.drain() {
            unsafe { ksl_miniaudio_sys::ksl_ma_sound_destroy(music.as_ptr()) };
        }
        for (_, entry) in self.streams.drain() {
            unsafe { ksl_miniaudio_sys::ksl_ma_stream_destroy(entry.stream.as_ptr()) };
        }
        if let Some(engine) = self.engine.take() {
            unsafe { ksl_miniaudio_sys::ksl_ma_engine_destroy(engine.as_ptr()) };
        }
    }

    fn is_device_ready(&self) -> bool {
        self.engine.is_some()
    }

    fn set_master_volume(&mut self, volume: f32) {
        if let Some(engine) = self.engine {
            let _ =
                unsafe { ksl_miniaudio_sys::ksl_ma_engine_set_volume(engine.as_ptr(), volume) };
        }
    }

    fn set_stream_buffer_size_default(&mut self, frames: i32) {
        if frames > 0 {
            self.buffer_frames = u32::try_from(frames).unwrap_or(u32::MAX);
        }
    }

    fn load_sound(&mut self, path: &str) -> Result<u64, AudioError> {
        self.load(path, false)
    }

    fn unload_sound(&mut self, id: u64) {
        if let Some(sound) = self.sounds.remove(&id) {
            unsafe { ksl_miniaudio_sys::ksl_ma_sound_destroy(sound.as_ptr()) };
        }
    }

    fn play_sound(&mut self, id: u64) -> Result<(), AudioError> {
        Self::play_sound_like(self.sound(id)?, true)
    }

    fn stop_sound(&mut self, id: u64) -> Result<(), AudioError> {
        Self::stop_sound_like(self.sound(id)?)
    }

    fn pause_sound(&mut self, id: u64) -> Result<(), AudioError> {
        Self::pause_sound_like(self.sound(id)?)
    }

    fn resume_sound(&mut self, id: u64) -> Result<(), AudioError> {
        Self::resume_sound_like(self.sound(id)?)
    }

    fn is_sound_playing(&self, id: u64) -> Result<bool, AudioError> {
        Ok(Self::is_sound_like_playing(self.sound(id)?))
    }

    fn set_sound_volume(&mut self, id: u64, volume: f32) -> Result<(), AudioError> {
        Self::set_sound_like_volume(self.sound(id)?, volume)
    }

    fn set_sound_pitch(&mut self, id: u64, pitch: f32) -> Result<(), AudioError> {
        Self::set_sound_like_pitch(self.sound(id)?, pitch)
    }

    fn set_sound_pan(&mut self, id: u64, pan: f32) -> Result<(), AudioError> {
        Self::set_sound_like_pan(self.sound(id)?, pan)
    }

    fn load_music(&mut self, path: &str) -> Result<u64, AudioError> {
        self.load(path, true)
    }

    fn unload_music(&mut self, id: u64) {
        if let Some(music) = self.music.remove(&id) {
            unsafe { ksl_miniaudio_sys::ksl_ma_sound_destroy(music.as_ptr()) };
        }
    }

    fn play_music(&mut self, id: u64) -> Result<(), AudioError> {
        Self::play_sound_like(self.music(id)?, false)
    }

    fn stop_music(&mut self, id: u64) -> Result<(), AudioError> {
        Self::stop_sound_like(self.music(id)?)
    }

    fn pause_music(&mut self, id: u64) -> Result<(), AudioError> {
        Self::pause_sound_like(self.music(id)?)
    }

    fn resume_music(&mut self, id: u64) -> Result<(), AudioError> {
        Self::resume_sound_like(self.music(id)?)
    }

    fn is_music_playing(&self, id: u64) -> Result<bool, AudioError> {
        Ok(Self::is_sound_like_playing(self.music(id)?))
    }

    fn set_music_volume(&mut self, id: u64, volume: f32) -> Result<(), AudioError> {
        Self::set_sound_like_volume(self.music(id)?, volume)
    }

    fn set_music_pitch(&mut self, id: u64, pitch: f32) -> Result<(), AudioError> {
        Self::set_sound_like_pitch(self.music(id)?, pitch)
    }

    fn set_music_pan(&mut self, id: u64, pan: f32) -> Result<(), AudioError> {
        Self::set_sound_like_pan(self.music(id)?, pan)
    }

    fn music_time_length(&self, id: u64) -> Result<f32, AudioError> {
        let music = self.music(id)?;
        let mut seconds = 0.0;
        let result = unsafe {
            ksl_miniaudio_sys::ksl_ma_sound_length_seconds(music.as_ptr(), &raw mut seconds)
        };
        Self::stream_time(result, seconds)
    }

    fn music_time_played(&self, id: u64) -> Result<f32, AudioError> {
        let music = self.music(id)?;
        let mut seconds = 0.0;
        let result = unsafe {
            ksl_miniaudio_sys::ksl_ma_sound_cursor_seconds(music.as_ptr(), &raw mut seconds)
        };
        Self::stream_time(result, seconds)
    }

    fn seek_music(&mut self, id: u64, seconds: f32) -> Result<(), AudioError> {
        let music = self.music(id)?;
        check(unsafe { ksl_miniaudio_sys::ksl_ma_sound_seek_seconds(music.as_ptr(), seconds) })
    }

    fn load_audio_stream(
        &mut self,
        sample_rate: u32,
        channels: u32,
    ) -> Result<u64, AudioError> {
        let engine = self.engine()?;
        let mut result = 0;
        // 流式缓冲按双子缓冲组织: 默认大小是子缓冲容量, 总容量翻倍.
        let capacity = self.buffer_frames.saturating_mul(2);
        let ptr = unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_create(
                engine.as_ptr(),
                sample_rate,
                channels,
                capacity,
                &raw mut result,
            )
        };
        let stream = NonNull::new(ptr).ok_or_else(|| audio_error(result))?;
        let id = self.allocate();
        self.streams.insert(
            id,
            StreamEntry {
                stream,
                channels,
                capacity: self.buffer_frames,
            },
        );
        Ok(id)
    }

    fn unload_audio_stream(&mut self, id: u64) {
        if let Some(entry) = self.streams.remove(&id) {
            unsafe { ksl_miniaudio_sys::ksl_ma_stream_destroy(entry.stream.as_ptr()) };
        }
    }

    fn is_audio_stream_processed(&self, id: u64) -> Result<bool, AudioError> {
        let entry = self.stream(id)?;
        let free =
            unsafe { ksl_miniaudio_sys::ksl_ma_stream_free_frames(entry.stream.as_ptr()) };
        Ok(free >= entry.capacity)
    }

    fn update_audio_stream(&mut self, id: u64, samples: &[f32]) -> Result<(), AudioError> {
        let entry = self.stream(id)?;
        let channels = usize::try_from(entry.channels).expect("声道数来自 u32");
        if !samples.len().is_multiple_of(channels) {
            return Err(AudioError::InvalidArgument(
                "样本数必须是声道数的整数倍".to_string(),
            ));
        }
        let frames = samples.len() / channels;
        let Ok(frames) = u32::try_from(frames) else {
            return Err(AudioError::InvalidArgument("音频帧数超出范围".to_string()));
        };
        if frames > entry.capacity {
            return Err(AudioError::InvalidArgument(
                "音频帧数超出流缓冲区容量".to_string(),
            ));
        }
        let free =
            unsafe { ksl_miniaudio_sys::ksl_ma_stream_free_frames(entry.stream.as_ptr()) };
        if frames > free {
            return Err(AudioError::InvalidArgument("音频流缓冲区空间不足".to_string()));
        }
        let mut written = 0;
        check(unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_write(
                entry.stream.as_ptr(),
                samples.as_ptr(),
                frames,
                &raw mut written,
            )
        })?;
        if written != frames {
            return Err(AudioError::Backend("音频流写入不完整".to_string()));
        }
        Ok(())
    }

    fn play_audio_stream(&mut self, id: u64) -> Result<(), AudioError> {
        check(unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_play(self.stream(id)?.stream.as_ptr())
        })
    }

    fn stop_audio_stream(&mut self, id: u64) -> Result<(), AudioError> {
        check(unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_stop(self.stream(id)?.stream.as_ptr())
        })
    }

    fn pause_audio_stream(&mut self, id: u64) -> Result<(), AudioError> {
        check(unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_pause(self.stream(id)?.stream.as_ptr())
        })
    }

    fn resume_audio_stream(&mut self, id: u64) -> Result<(), AudioError> {
        check(unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_resume(self.stream(id)?.stream.as_ptr())
        })
    }

    fn is_audio_stream_playing(&self, id: u64) -> Result<bool, AudioError> {
        Ok(unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_is_playing(self.stream(id)?.stream.as_ptr())
        } != 0)
    }

    fn set_audio_stream_volume(&mut self, id: u64, volume: f32) -> Result<(), AudioError> {
        check(unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_set_volume(
                self.stream(id)?.stream.as_ptr(),
                volume,
            )
        })
    }

    fn set_audio_stream_pitch(&mut self, id: u64, pitch: f32) -> Result<(), AudioError> {
        check(unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_set_pitch(self.stream(id)?.stream.as_ptr(), pitch)
        })
    }

    fn set_audio_stream_pan(&mut self, id: u64, pan: f32) -> Result<(), AudioError> {
        check(unsafe {
            ksl_miniaudio_sys::ksl_ma_stream_set_pan(self.stream(id)?.stream.as_ptr(), pan)
        })
    }
}

impl Drop for MiniaudioBackend {
    fn drop(&mut self) {
        self.close_device();
    }
}

fn cstring(text: &str) -> Result<CString, AudioError> {
    CString::new(text).map_err(|_| AudioError::InvalidArgument("路径包含 NUL".to_string()))
}

fn check(result: c_int) -> Result<(), AudioError> {
    if result == 0 {
        Ok(())
    } else {
        Err(audio_error(result))
    }
}

fn audio_error(result: c_int) -> AudioError {
    let ptr = unsafe { ksl_miniaudio_sys::ksl_ma_result_description(result) };
    if ptr.is_null() {
        return AudioError::Backend(format!("miniaudio 错误 {result}"));
    }
    let message = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
    AudioError::Backend(message)
}
