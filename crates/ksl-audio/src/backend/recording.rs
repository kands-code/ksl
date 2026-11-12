//! 无音频设备的录制后端.
//!
//! 记录设备状态, 资源与缓冲更新; 克隆共享同一份记录, 便于测试在服务之外读取.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ksl_catalog::audio::AudioError;
use parking_lot::Mutex;

use super::AudioBackend;

#[derive(Debug, Clone)]
pub(crate) struct RecordingAudioBackend {
    inner: Arc<Mutex<RecordingState>>,
}

#[derive(Debug)]
struct RecordingState {
    open: bool,
    next_resource: u64,
    sounds: HashMap<u64, String>,
    music: HashMap<u64, String>,
    streams: HashMap<u64, u32>,
    playing_sounds: HashSet<u64>,
    playing_music: HashSet<u64>,
    playing_streams: HashSet<u64>,
    stream_updates: Vec<(u64, usize)>,
}

impl Default for RecordingAudioBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg_attr(not(test), allow(dead_code))]
impl RecordingAudioBackend {
    /// 新建录制后端.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(RecordingState {
                open: false,
                next_resource: 1,
                sounds: HashMap::new(),
                music: HashMap::new(),
                streams: HashMap::new(),
                playing_sounds: HashSet::new(),
                playing_music: HashSet::new(),
                playing_streams: HashSet::new(),
                stream_updates: Vec::new(),
            })),
        }
    }

    /// 音频流缓冲更新的帧数记录.
    #[must_use]
    pub(crate) fn stream_updates(&self) -> Vec<(u64, usize)> {
        self.inner.lock().stream_updates.clone()
    }

    fn allocate(state: &mut RecordingState) -> u64 {
        let id = state.next_resource;
        state.next_resource += 1;
        id
    }
}

fn check_device(open: bool) -> Result<(), AudioError> {
    if open {
        Ok(())
    } else {
        Err(AudioError::NotInitialized)
    }
}

impl AudioBackend for RecordingAudioBackend {
    fn init_device(&mut self) -> Result<(), AudioError> {
        let mut state = self.inner.lock();
        if state.open {
            return Err(AudioError::AlreadyInitialized);
        }
        state.open = true;
        Ok(())
    }

    fn close_device(&mut self) {
        let mut state = self.inner.lock();
        state.open = false;
        state.sounds.clear();
        state.music.clear();
        state.streams.clear();
        state.playing_sounds.clear();
        state.playing_music.clear();
        state.playing_streams.clear();
        state.stream_updates.clear();
    }

    fn is_device_ready(&self) -> bool {
        self.inner.lock().open
    }

    fn set_master_volume(&mut self, _volume: f32) {}

    fn set_stream_buffer_size_default(&mut self, _frames: i32) {}

    fn load_sound(&mut self, path: &str) -> Result<u64, AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        let id = Self::allocate(&mut state);
        state.sounds.insert(id, path.to_string());
        Ok(id)
    }

    fn unload_sound(&mut self, id: u64) {
        let mut state = self.inner.lock();
        state.sounds.remove(&id);
        state.playing_sounds.remove(&id);
    }

    fn play_sound(&mut self, id: u64) -> Result<(), AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        if !state.sounds.contains_key(&id) {
            return Err(AudioError::InvalidResource);
        }
        state.playing_sounds.insert(id);
        Ok(())
    }

    fn stop_sound(&mut self, id: u64) -> Result<(), AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        if !state.sounds.contains_key(&id) {
            return Err(AudioError::InvalidResource);
        }
        state.playing_sounds.remove(&id);
        Ok(())
    }

    fn pause_sound(&mut self, id: u64) -> Result<(), AudioError> {
        self.stop_sound(id)
    }

    fn resume_sound(&mut self, id: u64) -> Result<(), AudioError> {
        self.play_sound(id)
    }

    fn is_sound_playing(&self, id: u64) -> Result<bool, AudioError> {
        let state = self.inner.lock();
        check_device(state.open)?;
        if !state.sounds.contains_key(&id) {
            return Err(AudioError::InvalidResource);
        }
        Ok(state.playing_sounds.contains(&id))
    }

    fn set_sound_volume(&mut self, id: u64, _volume: f32) -> Result<(), AudioError> {
        self.sound_exists(id)
    }

    fn set_sound_pitch(&mut self, id: u64, _pitch: f32) -> Result<(), AudioError> {
        self.sound_exists(id)
    }

    fn set_sound_pan(&mut self, id: u64, _pan: f32) -> Result<(), AudioError> {
        self.sound_exists(id)
    }

    fn load_music(&mut self, path: &str) -> Result<u64, AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        let id = Self::allocate(&mut state);
        state.music.insert(id, path.to_string());
        Ok(id)
    }

    fn unload_music(&mut self, id: u64) {
        let mut state = self.inner.lock();
        state.music.remove(&id);
        state.playing_music.remove(&id);
    }

    fn play_music(&mut self, id: u64) -> Result<(), AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        if !state.music.contains_key(&id) {
            return Err(AudioError::InvalidResource);
        }
        state.playing_music.insert(id);
        Ok(())
    }

    fn stop_music(&mut self, id: u64) -> Result<(), AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        if !state.music.contains_key(&id) {
            return Err(AudioError::InvalidResource);
        }
        state.playing_music.remove(&id);
        Ok(())
    }

    fn pause_music(&mut self, id: u64) -> Result<(), AudioError> {
        self.stop_music(id)
    }

    fn resume_music(&mut self, id: u64) -> Result<(), AudioError> {
        self.play_music(id)
    }

    fn is_music_playing(&self, id: u64) -> Result<bool, AudioError> {
        let state = self.inner.lock();
        check_device(state.open)?;
        if !state.music.contains_key(&id) {
            return Err(AudioError::InvalidResource);
        }
        Ok(state.playing_music.contains(&id))
    }

    fn set_music_volume(&mut self, id: u64, _volume: f32) -> Result<(), AudioError> {
        self.music_exists(id)
    }

    fn set_music_pitch(&mut self, id: u64, _pitch: f32) -> Result<(), AudioError> {
        self.music_exists(id)
    }

    fn set_music_pan(&mut self, id: u64, _pan: f32) -> Result<(), AudioError> {
        self.music_exists(id)
    }

    fn music_time_length(&self, id: u64) -> Result<f32, AudioError> {
        self.music_exists(id).map(|()| 0.0)
    }

    fn music_time_played(&self, id: u64) -> Result<f32, AudioError> {
        self.music_exists(id).map(|()| 0.0)
    }

    fn seek_music(&mut self, id: u64, _seconds: f32) -> Result<(), AudioError> {
        self.music_exists(id)
    }

    fn load_audio_stream(
        &mut self,
        _sample_rate: u32,
        channels: u32,
    ) -> Result<u64, AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        let id = Self::allocate(&mut state);
        state.streams.insert(id, channels);
        Ok(id)
    }

    fn unload_audio_stream(&mut self, id: u64) {
        let mut state = self.inner.lock();
        state.streams.remove(&id);
        state.playing_streams.remove(&id);
    }

    fn is_audio_stream_processed(&self, id: u64) -> Result<bool, AudioError> {
        self.stream_exists(id).map(|()| true)
    }

    fn update_audio_stream(&mut self, id: u64, samples: &[f32]) -> Result<(), AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        let Some(channels) = state.streams.get(&id).copied() else {
            return Err(AudioError::InvalidResource);
        };
        let channels = usize::try_from(channels).expect("声道数来自 u32");
        if !samples.len().is_multiple_of(channels) {
            return Err(AudioError::InvalidArgument(
                "样本数必须是声道数的整数倍".to_string(),
            ));
        }
        state.stream_updates.push((id, samples.len() / channels));
        Ok(())
    }

    fn play_audio_stream(&mut self, id: u64) -> Result<(), AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        if !state.streams.contains_key(&id) {
            return Err(AudioError::InvalidResource);
        }
        state.playing_streams.insert(id);
        Ok(())
    }

    fn stop_audio_stream(&mut self, id: u64) -> Result<(), AudioError> {
        let mut state = self.inner.lock();
        check_device(state.open)?;
        if !state.streams.contains_key(&id) {
            return Err(AudioError::InvalidResource);
        }
        state.playing_streams.remove(&id);
        Ok(())
    }

    fn pause_audio_stream(&mut self, id: u64) -> Result<(), AudioError> {
        self.stop_audio_stream(id)
    }

    fn resume_audio_stream(&mut self, id: u64) -> Result<(), AudioError> {
        self.play_audio_stream(id)
    }

    fn is_audio_stream_playing(&self, id: u64) -> Result<bool, AudioError> {
        let state = self.inner.lock();
        check_device(state.open)?;
        if !state.streams.contains_key(&id) {
            return Err(AudioError::InvalidResource);
        }
        Ok(state.playing_streams.contains(&id))
    }

    fn set_audio_stream_volume(&mut self, id: u64, _volume: f32) -> Result<(), AudioError> {
        self.stream_exists(id)
    }

    fn set_audio_stream_pitch(&mut self, id: u64, _pitch: f32) -> Result<(), AudioError> {
        self.stream_exists(id)
    }

    fn set_audio_stream_pan(&mut self, id: u64, _pan: f32) -> Result<(), AudioError> {
        self.stream_exists(id)
    }
}

impl RecordingAudioBackend {
    fn sound_exists(&self, id: u64) -> Result<(), AudioError> {
        let state = self.inner.lock();
        check_device(state.open)?;
        state
            .sounds
            .contains_key(&id)
            .then_some(())
            .ok_or(AudioError::InvalidResource)
    }

    fn music_exists(&self, id: u64) -> Result<(), AudioError> {
        let state = self.inner.lock();
        check_device(state.open)?;
        state
            .music
            .contains_key(&id)
            .then_some(())
            .ok_or(AudioError::InvalidResource)
    }

    fn stream_exists(&self, id: u64) -> Result<(), AudioError> {
        let state = self.inner.lock();
        check_device(state.open)?;
        state
            .streams
            .contains_key(&id)
            .then_some(())
            .ok_or(AudioError::InvalidResource)
    }
}
