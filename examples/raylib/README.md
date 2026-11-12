# raylib 示例移植

`examples/raylib` 是 raylib 6.2 官方示例的 ksl 移植. 文件与官方示例同名,
结构尽量一一对应; 差异记录在 `移植差异` 一节与各文件开头的注释中.

图形示例需要 `--features raylib`, 音频示例还需要 `--features audio`:

```bash
cargo run -p ksl-cli --features raylib -- \
  run examples/raylib/core/core_basic_window.ksl
cargo run -p ksl-cli --features raylib,audio -- \
  run examples/raylib/audio/audio_sound_loading.ksl
```

关闭窗口退出.

## 示例

- `core/core_basic_window.ksl`: 最小窗口与文本绘制.
- `core/core_input_keys.ksl`: 方向键; 键盘状态与小球移动.
- `core/core_input_mouse.ksl`: 鼠标; 鼠标位置与按钮颜色.
- `core/core_input_mouse_wheel.ksl`: 鼠标滚轮; 滚轮移动方块.
- `core/core_scissor_test.ksl`: 鼠标, S; 矩形裁剪区域.
- `shapes/shapes_bouncing_ball.ksl`: SPACE, G; 弹跳, 暂停与重力.
- `shapes/shapes_collision_area.ksl`: 鼠标, SPACE; 矩形碰撞区域.
- `shapes/shapes_colors_palette.ksl`: 鼠标, SPACE; 颜色盘与名称.
- `shapes/shapes_following_eyes.ksl`: 鼠标; 虹膜跟随鼠标.
- `shapes/shapes_double_pendulum.ksl`: 双摆物理与轨迹.
- `shapes/shapes_logo_raylib.ksl`: 用图元绘制 raylib 标志.
- `text/text_format_text.ksl`: 文本格式化.
- `text/text_input_box.ksl`: 键盘; 输入框与字符输入.
- `textures/textures_sprite_animation.ksl`: 左右键; 精灵动画与帧速度.
- `shaders/shaders_julia_set.ksl`: 鼠标, 1-6, R, SPACE, 左右键, F1; Julia 集着色器.
- `audio/audio_raw_stream.ksl`: 上下键, 左右键; 生成正弦波音频流.
- `audio/audio_music_stream.ksl`: SPACE, P, 左右键, 上下键; 音乐流, 声像与音量.
- `audio/audio_sound_loading.ksl`: SPACE, ENTER; WAV 与 OGG 声音.

## 移植差异

- 窗口与帧边界使用 `@Window`, `BeginFrame[]` 与 `EndFrame[]`,
  对应官方示例的 `InitWindow`, `BeginDrawing` 与 `EndDrawing`.
- `core_input_mouse` 未移植 H 键隐藏光标, 当前没有光标显隐接口.
- `shapes_bouncing_ball` 未启用 MSAA.
- `shapes_colors_palette` 的行间距按整数行号计算; 官方示例的 10px 偏移项使用浮点除法,
  同一行的矩形会逐列下移.
- `shapes_double_pendulum` 使用 `WindowOption/HighDpi[]`; 官方示例的
  `FLAG_WINDOW_HIGHDPI` 对应此选项. 窗口改为 800×800 并将支点移到窗口中心,
  使完整轨迹可见.
- `shaders_julia_set` 通过 uniform 名设置着色器值; 官方示例使用 uniform 位置.
  窗口改为 1000×650, 控制文字位于 Julia 集上方的独立面板; Julia 集保持 800×450
  并居中, 初始缩放从 0.75 调到 0.6, 四周留有空白.
- `textures_sprite_animation` 使用 `DrawTextureRegion` 对应 `DrawTextureRec`.
- `text_format_text` 使用 ksl 格式化字符串对应官方 `TextFormat`.
- `audio_raw_stream` 用 `MonotonicMillis` 计算波形窗口, 官方使用 `GetTime`.
- `audio_music_stream` 的流式推进由音频后端自动完成; 官方示例每帧调用 `UpdateMusicStream`.

## 资源

资源位于 `resources/`, 只包含这些示例用到的文件. 来源与许可证见
[`resources/NOTICE.md`](resources/NOTICE.md). `scarfy.png` 为 CC BY-NC 4.0,
其余素材为 CC0 或 raylib 示例代码的 zlib 许可.

## 来源

官方示例来自 raylib 6.2:

- <https://github.com/raysan5/raylib/tree/6.2/examples/core>
- <https://github.com/raysan5/raylib/tree/6.2/examples/shapes>
- <https://github.com/raysan5/raylib/tree/6.2/examples/text>
- <https://github.com/raysan5/raylib/tree/6.2/examples/textures>
- <https://github.com/raysan5/raylib/tree/6.2/examples/shaders>
- <https://github.com/raysan5/raylib/tree/6.2/examples/audio>
