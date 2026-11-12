//! 音频后端接口.
//!
//! 后端在一次调度线程内调用. 服务层检查设备开关与通用参数范围;
//! 后端检查资源句柄并执行具体操作. 各方法的失败条件见方法文档.

#![allow(clippy::missing_errors_doc)]

use ksl_catalog::audio::AudioError;

#[cfg(feature = "miniaudio")]
pub(crate) mod miniaudio;
#[cfg(any(test, feature = "testing"))]
pub(crate) mod recording;

/// 音频后端.
pub(crate) trait AudioBackend: Send {
    /// 初始化音频设备.
    ///
    /// # Errors
    ///
    /// 设备已初始化或后端拒绝初始化时返回错误.
    fn init_device(&mut self) -> Result<(), AudioError>;

    /// 关闭音频设备并释放全部资源.
    fn close_device(&mut self);

    /// 设备是否就绪.
    fn is_device_ready(&self) -> bool;

    /// 设置主音量.
    fn set_master_volume(&mut self, volume: f32);

    /// 设置之后新建音频流的子缓冲区容量.
    fn set_stream_buffer_size_default(&mut self, frames: i32);

    /// 加载声音.
    ///
    /// # Errors
    ///
    /// 文件缺失, 解码失败或设备未就绪时返回错误.
    fn load_sound(&mut self, path: &str) -> Result<u64, AudioError>;

    /// 卸载声音; 未知编号时无操作.
    fn unload_sound(&mut self, id: u64);

    /// 播放声音.
    ///
    /// # Errors
    ///
    /// 设备未就绪或句柄无效时返回错误.
    fn play_sound(&mut self, id: u64) -> Result<(), AudioError>;

    /// 停止声音.
    fn stop_sound(&mut self, id: u64) -> Result<(), AudioError>;

    /// 暂停声音.
    fn pause_sound(&mut self, id: u64) -> Result<(), AudioError>;

    /// 恢复声音.
    fn resume_sound(&mut self, id: u64) -> Result<(), AudioError>;

    /// 声音是否正在播放.
    fn is_sound_playing(&self, id: u64) -> Result<bool, AudioError>;

    /// 设置声音音量.
    fn set_sound_volume(&mut self, id: u64, volume: f32) -> Result<(), AudioError>;

    /// 设置声音音高.
    fn set_sound_pitch(&mut self, id: u64, pitch: f32) -> Result<(), AudioError>;

    /// 设置声音声像.
    fn set_sound_pan(&mut self, id: u64, pan: f32) -> Result<(), AudioError>;

    /// 加载音乐流.
    ///
    /// # Errors
    ///
    /// 文件缺失, 解码失败或设备未就绪时返回错误.
    fn load_music(&mut self, path: &str) -> Result<u64, AudioError>;

    /// 卸载音乐流; 未知编号时无操作.
    fn unload_music(&mut self, id: u64);

    /// 播放音乐.
    fn play_music(&mut self, id: u64) -> Result<(), AudioError>;

    /// 停止音乐.
    fn stop_music(&mut self, id: u64) -> Result<(), AudioError>;

    /// 暂停音乐.
    fn pause_music(&mut self, id: u64) -> Result<(), AudioError>;

    /// 恢复音乐.
    fn resume_music(&mut self, id: u64) -> Result<(), AudioError>;

    /// 音乐是否正在播放.
    fn is_music_playing(&self, id: u64) -> Result<bool, AudioError>;

    /// 设置音乐音量.
    fn set_music_volume(&mut self, id: u64, volume: f32) -> Result<(), AudioError>;

    /// 设置音乐音高.
    fn set_music_pitch(&mut self, id: u64, pitch: f32) -> Result<(), AudioError>;

    /// 设置音乐声像.
    fn set_music_pan(&mut self, id: u64, pan: f32) -> Result<(), AudioError>;

    /// 音乐总时长, 单位秒.
    fn music_time_length(&self, id: u64) -> Result<f32, AudioError>;

    /// 音乐已播放时长, 单位秒.
    fn music_time_played(&self, id: u64) -> Result<f32, AudioError>;

    /// 跳转音乐播放位置, 单位秒.
    fn seek_music(&mut self, id: u64, seconds: f32) -> Result<(), AudioError>;

    /// 创建原始音频流; 样本为交错排列的 32 位浮点值.
    ///
    /// # Errors
    ///
    /// 参数非法, 设备未就绪或后端创建失败时返回错误.
    fn load_audio_stream(&mut self, sample_rate: u32, channels: u32)
    -> Result<u64, AudioError>;

    /// 卸载音频流; 未知编号时无操作.
    fn unload_audio_stream(&mut self, id: u64);

    /// 音频流缓冲区是否需要填充.
    fn is_audio_stream_processed(&self, id: u64) -> Result<bool, AudioError>;

    /// 写入交错样本; 样本数必须是声道数的整数倍.
    ///
    /// # Errors
    ///
    /// 句柄无效, 样本数不是声道数整数倍, 帧数超出缓冲区容量,
    /// 或缓冲区可用空间不足时返回错误.
    fn update_audio_stream(&mut self, id: u64, samples: &[f32]) -> Result<(), AudioError>;

    /// 播放音频流.
    fn play_audio_stream(&mut self, id: u64) -> Result<(), AudioError>;

    /// 停止音频流.
    fn stop_audio_stream(&mut self, id: u64) -> Result<(), AudioError>;

    /// 暂停音频流.
    fn pause_audio_stream(&mut self, id: u64) -> Result<(), AudioError>;

    /// 恢复音频流.
    fn resume_audio_stream(&mut self, id: u64) -> Result<(), AudioError>;

    /// 音频流是否正在播放.
    fn is_audio_stream_playing(&self, id: u64) -> Result<bool, AudioError>;

    /// 设置音频流音量.
    fn set_audio_stream_volume(&mut self, id: u64, volume: f32) -> Result<(), AudioError>;

    /// 设置音频流音高.
    fn set_audio_stream_pitch(&mut self, id: u64, pitch: f32) -> Result<(), AudioError>;

    /// 设置音频流声像.
    fn set_audio_stream_pan(&mut self, id: u64, pan: f32) -> Result<(), AudioError>;
}
