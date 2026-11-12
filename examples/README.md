# 示例

示例分为语言示例, 完整项目与 raylib 移植.

```bash
cargo run -p ksl-cli -- run examples/language/values.ksl
cargo run -p ksl-cli -- run examples/apps/text_report/main.ksl -- examples/apps/text_report/data/notes.txt
cargo run -p ksl-cli --features audio -- run examples/apps/jianpu_player/main.ksl
cargo run -p ksl-cli --features raylib -- run examples/raylib/core/core_basic_window.ksl
cargo run -p ksl-cli --features raylib,audio -- run examples/raylib/audio/audio_sound_loading.ksl
```

- `language/`: 按主题拆分的语言示例, 包括 values, functions, data, collections,
  strings, option_result, modules, concurrency, io 与 terminal.
- `apps/`: 完整项目; 运行方式与项目说明见各目录 README:
  - `text_report/`: 文件统计与 `$lib` 外部库.
  - `task_manager/`: 数据模型, 持久化与任务服务.
  - `p2p_chat/`: TCP 点对点聊天.
  - `jianpu_player/`: 纯文本简谱播放; 需要 `--features audio`.
- `raylib/`: raylib 6.2 官方示例的 ksl 移植, 按 core, shapes, text, textures,
  shaders 与 audio 分类; 运行方式, 操作与移植差异见
  `raylib/README.md`.

`apps` 下的项目带 `ksl.toml`; 进入项目目录后可以省略文件, 直接运行配置中的 `entry`.
