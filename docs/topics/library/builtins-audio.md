---
updated: 2026-12-09
---

# ksl 音频

音频能力是编译期可选能力. 未启用时, 本篇的类型与函数不在语言表面.
CLI 通过 `--features audio` 启用音频类型, 函数与 miniaudio 后端.
音频设备全局共享, 不绑定任务; 宿主在程序结束时关闭设备并释放全部资源.

## 1. 类型

- `Sound`: 已完整载入内存的声音.
- `Music`: 流式播放的音乐.
- `AudioStream`: 由程序推送样本的原始音频流.
- `AudioError`: 音频操作失败, 变体见第 6 节.

声音, 音乐与音频流都是不透明资源句柄, 由加载函数返回, 由显式卸载函数或关闭设备释放.
资源句柄只保存后端编号; 关闭设备后旧句柄全部失效.

## 2. 设备

- `InitAudioDevice[] : Result[nil, AudioError]`
- `CloseAudioDevice[] : nil`
  - 关闭设备并释放全部声音, 音乐与音频流; 未打开时无操作.
- `IsAudioDeviceReady[] : bool`
- `SetMasterVolume[volume : f32] : nil`
- `SetAudioStreamBufferSizeDefault[frames : i32] : nil`
  - 设置之后新建音频流的子缓冲区容量, 单位为帧; 帧数必须为正.
  - 总环形缓冲容量是子缓冲区容量的两倍.

音频设备打开时重复初始化返回 `AudioError/AlreadyInitialized`.
设备未初始化时, `InitAudioDevice` 正常初始化, `CloseAudioDevice` 为空操作,
`IsAudioDeviceReady` 返回 false; 其余函数报告 `AudioError/NotInitialized`,
其中返回 `Result` 的以 `Err` 返回, 其余按运行时错误处理.
音量必须是 0 至 1 的有限数, 声像必须是 -1 至 1 的有限数, 音高必须为正的有限数.
参数越界时, 返回 `Result` 的函数给出 `AudioError/InvalidArgument`, 其余按运行时错误处理.

## 3. 声音

- `LoadSound[path : string] : Result[Sound, AudioError]`
  - 相对路径按进程工作目录解析; 模块内可用 `GetModuleDirectory[]` 拼接.
- `UnloadSound[sound : Sound] : nil`
- `PlaySound[sound : Sound] : nil`
- `StopSound[sound : Sound] : nil`
  - 停止并回到开头.
- `PauseSound[sound : Sound] : nil`
  - 暂停并保留播放位置.
- `ResumeSound[sound : Sound] : nil`
- `IsSoundPlaying[sound : Sound] : bool`
- `SetSoundVolume[sound : Sound, volume : f32] : nil`
- `SetSoundPitch[sound : Sound, pitch : f32] : nil`
- `SetSoundPan[sound : Sound, pan : f32] : nil`

声音适合短音频. 声像范围为 -1 至 1; 音高以 1.0 为原始速度.

## 4. 音乐

- `LoadMusic[path : string] : Result[Music, AudioError]`
  - 相对路径按进程工作目录解析; 模块内可用 `GetModuleDirectory[]` 拼接.
- `UnloadMusic[music : Music] : nil`
- `PlayMusic[music : Music] : nil`
- `StopMusic[music : Music] : nil`
  - 停止并回到开头.
- `PauseMusic[music : Music] : nil`
  - 暂停并保留播放位置.
- `ResumeMusic[music : Music] : nil`
- `IsMusicPlaying[music : Music] : bool`
- `SetMusicVolume[music : Music, volume : f32] : nil`
- `SetMusicPitch[music : Music, pitch : f32] : nil`
- `SetMusicPan[music : Music, pan : f32] : nil`
- `GetMusicTimeLength[music : Music] : f32`
  - 总时长, 单位秒.
- `GetMusicTimePlayed[music : Music] : f32`
  - 已播放时长, 单位秒.
- `SeekMusic[music : Music, seconds : f32] : nil`
  - 跳转到指定秒数; 秒数必须为非负有限值.

音乐适合长音频; 流式解码由后端自动推进.

## 5. 原始音频流

- `LoadAudioStream[sampleRate : u32, channels : u32] : Result[AudioStream, AudioError]`
  - 样本格式固定为 32 位浮点; 采样率必须为正, 声道数为 1 或 2.
- `UnloadAudioStream[stream : AudioStream] : nil`
- `IsAudioStreamProcessed[stream : AudioStream] : bool`
  - 缓冲区空闲帧数达到子缓冲区容量时返回 true.
- `UpdateAudioStream[stream : AudioStream, samples : List[f32]] : nil`
  - 写入交错样本; 样本数必须是声道数的整数倍, 帧数为样本数除以声道数.
  - 帧数不得超过子缓冲区容量; 空间不足时返回运行时错误, 不截断写入.
- `PlayAudioStream[stream : AudioStream] : nil`
- `StopAudioStream[stream : AudioStream] : nil`
  - 停止播放并清空缓冲区.
- `PauseAudioStream[stream : AudioStream] : nil`
- `ResumeAudioStream[stream : AudioStream] : nil`
- `IsAudioStreamPlaying[stream : AudioStream] : bool`
- `SetAudioStreamVolume[stream : AudioStream, volume : f32] : nil`
- `SetAudioStreamPitch[stream : AudioStream, pitch : f32] : nil`
- `SetAudioStreamPan[stream : AudioStream, pan : f32] : nil`

推送模式由调用方轮询 `IsAudioStreamProcessed` 后调用 `UpdateAudioStream`, 不使用回调.
停止会清空缓冲区; 暂停保留缓冲区, 恢复后继续播放.
程序生成声音时, 样本值通常在 -1 至 1 之间.

## 6. 错误

`AudioError` 的变体:

- `NotInitialized`
- `AlreadyInitialized`
- `InvalidResource`
- `InvalidArgument[string]`
- `Backend[string]`

音频文件由 miniaudio 解码, OGG 由 stb_vorbis 解码; 常见格式为 wav, mp3, flac 与 ogg.
`InitAudioDevice`, `LoadSound`, `LoadMusic` 与 `LoadAudioStream` 的失败通过 `Result` 返回;
其余音频函数在调用失败时直接报运行时错误.
