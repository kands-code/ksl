//! 音频服务: 设备生命周期与资源调用.
//!
//! 音频设备全局共享, 不绑定任务; 关闭设备时释放全部资源.

use ksl_catalog::audio::AudioError;
use parking_lot::Mutex;

use crate::backend::AudioBackend;

/// 服务层状态.
#[derive(Debug, Default)]
struct ServiceState {
    open: bool,
}

/// 音频服务.
pub struct AudioService {
    backend: Mutex<Box<dyn AudioBackend>>,
    state: Mutex<ServiceState>,
}

impl AudioService {
    #[cfg(any(feature = "miniaudio", test, feature = "testing"))]
    fn with_backend(backend: Box<dyn AudioBackend>) -> Self {
        Self {
            backend: Mutex::new(backend),
            state: Mutex::new(ServiceState::default()),
        }
    }

    /// 以 miniaudio 后端建立服务.
    #[cfg(feature = "miniaudio")]
    #[must_use]
    pub fn miniaudio() -> Self {
        Self::with_backend(Box::new(crate::backend::miniaudio::MiniaudioBackend::new()))
    }

    /// 以录制后端建立服务; 供无音频设备环境的测试使用.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn recording() -> Self {
        Self::with_backend(Box::new(crate::backend::recording::RecordingAudioBackend::new()))
    }

    /// 初始化音频设备.
    ///
    /// # Errors
    ///
    /// 设备已初始化或后端拒绝初始化时返回错误.
    pub(crate) fn init_device(&self) -> Result<(), AudioError> {
        let mut state = self.state.lock();
        if state.open {
            return Err(AudioError::AlreadyInitialized);
        }
        self.backend.lock().init_device()?;
        state.open = true;
        Ok(())
    }

    /// 关闭音频设备; 未打开时无操作.
    pub(crate) fn close_device(&self) {
        let mut state = self.state.lock();
        if state.open {
            self.backend.lock().close_device();
            state.open = false;
        }
    }

    /// 由宿主关闭音频设备.
    pub fn force_close(&self) {
        self.close_device();
    }

    /// 设备是否就绪.
    #[must_use]
    pub(crate) fn is_device_ready(&self) -> bool {
        self.state.lock().open && self.backend.lock().is_device_ready()
    }

    /// 设置主音量.
    ///
    /// # Errors
    ///
    /// 设备未初始化或音量越界时返回错误.
    pub(crate) fn set_master_volume(&self, volume: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_volume(volume)?;
        self.backend.lock().set_master_volume(volume);
        Ok(())
    }

    /// 设置之后新建音频流的子缓冲区容量, 单位为帧.
    ///
    /// # Errors
    ///
    /// 设备未初始化或帧数非正时返回错误.
    pub(crate) fn set_stream_buffer_size_default(&self, frames: i32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_buffer_frames(frames)?;
        self.backend.lock().set_stream_buffer_size_default(frames);
        Ok(())
    }

    /// 加载声音.
    ///
    /// # Errors
    ///
    /// 设备未初始化或后端加载失败时返回错误.
    pub(crate) fn load_sound(&self, path: &str) -> Result<u64, AudioError> {
        self.ensure_open()?;
        self.backend.lock().load_sound(path)
    }

    /// 卸载声音.
    ///
    /// # Errors
    ///
    /// 设备未初始化时返回错误.
    pub(crate) fn unload_sound(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().unload_sound(id);
        Ok(())
    }

    /// 播放声音.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn play_sound(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().play_sound(id)
    }

    /// 停止声音.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn stop_sound(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().stop_sound(id)
    }

    /// 暂停声音.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn pause_sound(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().pause_sound(id)
    }

    /// 恢复声音.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn resume_sound(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().resume_sound(id)
    }

    /// 声音是否正在播放.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn is_sound_playing(&self, id: u64) -> Result<bool, AudioError> {
        self.ensure_open()?;
        self.backend.lock().is_sound_playing(id)
    }

    /// 设置声音音量.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或音量越界时返回错误.
    pub(crate) fn set_sound_volume(&self, id: u64, volume: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_volume(volume)?;
        self.backend.lock().set_sound_volume(id, volume)
    }

    /// 设置声音音高.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或音高非法时返回错误.
    pub(crate) fn set_sound_pitch(&self, id: u64, pitch: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_pitch(pitch)?;
        self.backend.lock().set_sound_pitch(id, pitch)
    }

    /// 设置声音声像.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或声像越界时返回错误.
    pub(crate) fn set_sound_pan(&self, id: u64, pan: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_pan(pan)?;
        self.backend.lock().set_sound_pan(id, pan)
    }

    /// 加载音乐流.
    ///
    /// # Errors
    ///
    /// 设备未初始化或后端加载失败时返回错误.
    pub(crate) fn load_music(&self, path: &str) -> Result<u64, AudioError> {
        self.ensure_open()?;
        self.backend.lock().load_music(path)
    }

    /// 卸载音乐流.
    ///
    /// # Errors
    ///
    /// 设备未初始化时返回错误.
    pub(crate) fn unload_music(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().unload_music(id);
        Ok(())
    }

    /// 播放音乐.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn play_music(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().play_music(id)
    }

    /// 停止音乐.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn stop_music(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().stop_music(id)
    }

    /// 暂停音乐.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn pause_music(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().pause_music(id)
    }

    /// 恢复音乐.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn resume_music(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().resume_music(id)
    }

    /// 音乐是否正在播放.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn is_music_playing(&self, id: u64) -> Result<bool, AudioError> {
        self.ensure_open()?;
        self.backend.lock().is_music_playing(id)
    }

    /// 设置音乐音量.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或音量越界时返回错误.
    pub(crate) fn set_music_volume(&self, id: u64, volume: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_volume(volume)?;
        self.backend.lock().set_music_volume(id, volume)
    }

    /// 设置音乐音高.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或音高非法时返回错误.
    pub(crate) fn set_music_pitch(&self, id: u64, pitch: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_pitch(pitch)?;
        self.backend.lock().set_music_pitch(id, pitch)
    }

    /// 设置音乐声像.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或声像越界时返回错误.
    pub(crate) fn set_music_pan(&self, id: u64, pan: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_pan(pan)?;
        self.backend.lock().set_music_pan(id, pan)
    }

    /// 音乐总时长, 单位秒.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn music_time_length(&self, id: u64) -> Result<f32, AudioError> {
        self.ensure_open()?;
        self.backend.lock().music_time_length(id)
    }

    /// 音乐已播放时长, 单位秒.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn music_time_played(&self, id: u64) -> Result<f32, AudioError> {
        self.ensure_open()?;
        self.backend.lock().music_time_played(id)
    }

    /// 跳转音乐播放位置, 单位秒.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或位置非法时返回错误.
    pub(crate) fn seek_music(&self, id: u64, seconds: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_seek(seconds)?;
        self.backend.lock().seek_music(id, seconds)
    }

    /// 创建原始音频流.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 参数非法或后端创建失败时返回错误.
    pub(crate) fn load_audio_stream(
        &self,
        sample_rate: u32,
        channels: u32,
    ) -> Result<u64, AudioError> {
        self.ensure_open()?;
        validate_stream_format(sample_rate, channels)?;
        self.backend.lock().load_audio_stream(sample_rate, channels)
    }

    /// 卸载音频流.
    ///
    /// # Errors
    ///
    /// 设备未初始化时返回错误.
    pub(crate) fn unload_audio_stream(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().unload_audio_stream(id);
        Ok(())
    }

    /// 音频流缓冲区是否需要填充.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn is_audio_stream_processed(&self, id: u64) -> Result<bool, AudioError> {
        self.ensure_open()?;
        self.backend.lock().is_audio_stream_processed(id)
    }

    /// 写入交错样本.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效, 样本数不是声道数整数倍,
    /// 或帧数超出缓冲区容量与可用空间时返回错误.
    pub(crate) fn update_audio_stream(
        &self,
        id: u64,
        samples: &[f32],
    ) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().update_audio_stream(id, samples)
    }

    /// 播放音频流.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn play_audio_stream(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().play_audio_stream(id)
    }

    /// 停止音频流.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn stop_audio_stream(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().stop_audio_stream(id)
    }

    /// 暂停音频流.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn pause_audio_stream(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().pause_audio_stream(id)
    }

    /// 恢复音频流.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn resume_audio_stream(&self, id: u64) -> Result<(), AudioError> {
        self.ensure_open()?;
        self.backend.lock().resume_audio_stream(id)
    }

    /// 音频流是否正在播放.
    ///
    /// # Errors
    ///
    /// 设备未初始化或句柄无效时返回错误.
    pub(crate) fn is_audio_stream_playing(&self, id: u64) -> Result<bool, AudioError> {
        self.ensure_open()?;
        self.backend.lock().is_audio_stream_playing(id)
    }

    /// 设置音频流音量.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或音量越界时返回错误.
    pub(crate) fn set_audio_stream_volume(
        &self,
        id: u64,
        volume: f32,
    ) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_volume(volume)?;
        self.backend.lock().set_audio_stream_volume(id, volume)
    }

    /// 设置音频流音高.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或音高非法时返回错误.
    pub(crate) fn set_audio_stream_pitch(&self, id: u64, pitch: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_pitch(pitch)?;
        self.backend.lock().set_audio_stream_pitch(id, pitch)
    }

    /// 设置音频流声像.
    ///
    /// # Errors
    ///
    /// 设备未初始化, 句柄无效或声像越界时返回错误.
    pub(crate) fn set_audio_stream_pan(&self, id: u64, pan: f32) -> Result<(), AudioError> {
        self.ensure_open()?;
        validate_pan(pan)?;
        self.backend.lock().set_audio_stream_pan(id, pan)
    }

    fn ensure_open(&self) -> Result<(), AudioError> {
        if self.state.lock().open {
            Ok(())
        } else {
            Err(AudioError::NotInitialized)
        }
    }
}

fn validate_volume(volume: f32) -> Result<(), AudioError> {
    if volume.is_finite() && (0.0..=1.0).contains(&volume) {
        Ok(())
    } else {
        Err(AudioError::InvalidArgument(
            "音量必须是 0 至 1 的有限数".to_string(),
        ))
    }
}

fn validate_pan(pan: f32) -> Result<(), AudioError> {
    if pan.is_finite() && (-1.0..=1.0).contains(&pan) {
        Ok(())
    } else {
        Err(AudioError::InvalidArgument(
            "声像必须是 -1 至 1 的有限数".to_string(),
        ))
    }
}

fn validate_pitch(pitch: f32) -> Result<(), AudioError> {
    if pitch.is_finite() && pitch > 0.0 {
        Ok(())
    } else {
        Err(AudioError::InvalidArgument("音高必须是正的有限数".to_string()))
    }
}

fn validate_buffer_frames(frames: i32) -> Result<(), AudioError> {
    if frames > 0 {
        Ok(())
    } else {
        Err(AudioError::InvalidArgument(
            "音频流缓冲帧数必须为正".to_string(),
        ))
    }
}

fn validate_stream_format(sample_rate: u32, channels: u32) -> Result<(), AudioError> {
    if sample_rate == 0 {
        return Err(AudioError::InvalidArgument("音频流采样率必须为正".to_string()));
    }
    if !(1..=2).contains(&channels) {
        return Err(AudioError::InvalidArgument(
            "音频流声道数必须是 1 或 2".to_string(),
        ));
    }
    Ok(())
}

fn validate_seek(seconds: f32) -> Result<(), AudioError> {
    if seconds.is_finite() && seconds >= 0.0 {
        Ok(())
    } else {
        Err(AudioError::InvalidArgument(
            "音乐位置必须是非负有限秒数".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests;
