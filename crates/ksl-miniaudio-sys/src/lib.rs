//! ksl 需要的 miniaudio C shim.
//!
//! C 侧隐藏 `ma_engine`, `ma_sound` 与数据源结构, 只暴露稳定的指针与小函数.
//! 源文件版本固定, 由 `scripts/fetch-miniaudio.sh` 获取.

use std::ffi::{c_char, c_int, c_uint};

/// 音频引擎.
#[repr(C)]
pub struct Engine {
    _private: [u8; 0],
}

/// 文件声音.
#[repr(C)]
pub struct Sound {
    _private: [u8; 0],
}

/// 推送式音频流.
#[repr(C)]
pub struct Stream {
    _private: [u8; 0],
}

unsafe extern "C" {
    /// 创建引擎; 失败时返回空指针并写入结果码.
    pub fn ksl_ma_engine_create(
        sample_rate: c_uint,
        channels: c_uint,
        period_frames: c_uint,
        result: *mut c_int,
    ) -> *mut Engine;
    /// 销毁引擎.
    pub fn ksl_ma_engine_destroy(engine: *mut Engine);
    /// 设置引擎主音量.
    pub fn ksl_ma_engine_set_volume(engine: *mut Engine, volume: f32) -> c_int;

    /// 从文件加载声音; `streaming` 非零时流式播放.
    pub fn ksl_ma_sound_load_file(
        engine: *mut Engine,
        path: *const c_char,
        streaming: c_int,
        result: *mut c_int,
    ) -> *mut Sound;
    /// 销毁声音.
    pub fn ksl_ma_sound_destroy(sound: *mut Sound);
    /// 开始播放声音.
    pub fn ksl_ma_sound_play(sound: *mut Sound) -> c_int;
    /// 停止播放声音, 不回到开头.
    pub fn ksl_ma_sound_stop(sound: *mut Sound) -> c_int;
    /// 声音是否正在播放.
    pub fn ksl_ma_sound_is_playing(sound: *mut Sound) -> c_int;
    /// 声音是否已到结尾.
    pub fn ksl_ma_sound_at_end(sound: *mut Sound) -> c_int;
    /// 设置声音音量.
    pub fn ksl_ma_sound_set_volume(sound: *mut Sound, volume: f32) -> c_int;
    /// 设置声音声像.
    pub fn ksl_ma_sound_set_pan(sound: *mut Sound, pan: f32) -> c_int;
    /// 设置声音音高.
    pub fn ksl_ma_sound_set_pitch(sound: *mut Sound, pitch: f32) -> c_int;
    /// 跳转到指定秒数.
    pub fn ksl_ma_sound_seek_seconds(sound: *mut Sound, seconds: f32) -> c_int;
    /// 读取声音总时长.
    pub fn ksl_ma_sound_length_seconds(sound: *mut Sound, seconds: *mut f32) -> c_int;
    /// 读取声音当前播放位置.
    pub fn ksl_ma_sound_cursor_seconds(sound: *mut Sound, seconds: *mut f32) -> c_int;

    /// 创建推送式音频流.
    pub fn ksl_ma_stream_create(
        engine: *mut Engine,
        sample_rate: c_uint,
        channels: c_uint,
        capacity_frames: c_uint,
        result: *mut c_int,
    ) -> *mut Stream;
    /// 销毁音频流.
    pub fn ksl_ma_stream_destroy(stream: *mut Stream);
    /// 缓冲区尚可写入的帧数.
    pub fn ksl_ma_stream_free_frames(stream: *mut Stream) -> c_uint;
    /// 缓冲区容量帧数.
    pub fn ksl_ma_stream_capacity_frames(stream: *mut Stream) -> c_uint;
    /// 写入交错 f32 样本; 返回实际写入帧数.
    pub fn ksl_ma_stream_write(
        stream: *mut Stream,
        samples: *const f32,
        frames: c_uint,
        written: *mut c_uint,
    ) -> c_int;
    /// 开始播放音频流.
    pub fn ksl_ma_stream_play(stream: *mut Stream) -> c_int;
    /// 停止播放并清空缓冲.
    pub fn ksl_ma_stream_stop(stream: *mut Stream) -> c_int;
    /// 暂停播放, 保留缓冲.
    pub fn ksl_ma_stream_pause(stream: *mut Stream) -> c_int;
    /// 恢复播放.
    pub fn ksl_ma_stream_resume(stream: *mut Stream) -> c_int;
    /// 音频流是否正在播放.
    pub fn ksl_ma_stream_is_playing(stream: *mut Stream) -> c_int;
    /// 设置音频流音量.
    pub fn ksl_ma_stream_set_volume(stream: *mut Stream, volume: f32) -> c_int;
    /// 设置音频流声像.
    pub fn ksl_ma_stream_set_pan(stream: *mut Stream, pan: f32) -> c_int;
    /// 设置音频流音高.
    pub fn ksl_ma_stream_set_pitch(stream: *mut Stream, pitch: f32) -> c_int;

    /// miniaudio 结果码的说明.
    pub fn ksl_ma_result_description(result: c_int) -> *const c_char;
}
