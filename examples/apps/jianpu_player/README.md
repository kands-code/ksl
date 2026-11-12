# 简谱播放

读取纯文本简谱, 通过 `AudioStream` 实时合成并播放.
支持单声部旋律, 块状和弦, 快速琶音, 反复与第一第二结尾.

## 运行

从仓库根目录执行:

```bash
cargo run --release -p ksl-cli --features audio -- run \
  examples/apps/jianpu_player/main.ksl -- \
  examples/apps/jianpu_player/scores/twinkle.jianpu
```

进入项目目录后可以省略文件, 播放默认的 `scores/twinkle.jianpu`:

```bash
cd examples/apps/jianpu_player
cargo run --release -p ksl-cli --features audio -- run
```

示例只使用音频能力, 不依赖 raylib.
debug 构建也能播放普通旋律, 和弦密集时建议使用 `--release`.

## 记谱

- `tempo 100`: 每分钟拍数, 一拍为四分音符.
- `key C`: 1 的音高, 支持 C G D A E F Bb Eb F#.
- `gap 35`: 音符末尾的间隙, 单位毫秒, 不超过时值的四分之一.
- `arp 40`: 琶音中相邻音的间隔, 单位毫秒.
- `meter 4/4`: 只作记录, 当前不校验小节.
- `1` 到 `7`: 音级; `0` 为休止.
- `#4`, `b7`: 升降.
- `1'`, `1,`: 高八度与低八度, 可重复.
- `1_`, `1__`: 八分音符与十六分音符.
- `1.`: 附点.
- `-`: 延长前一个音符一拍.
- `|`: 小节线, 忽略.
- `|: ... :|`: 反复两遍.
- `|: ... :|x3`: 反复三遍, 可嵌套.
- `<1> ... <2> ...`: 第一结尾与第二结尾.
- `[1 3 5]`: 块状和弦.
- `[1 3 5]_`: 八分音符和弦.
- `~[1 3 5]`: 快速琶音.
- `#` 或 `//` 开头: 注释.

`tempo`, `key`, `gap` 与 `arp` 是全局设置, 写在曲谱开头.
和弦的时值后缀写在右括号后; 写在括号内会报错.
琶音的音的顺序决定方向, `~[1 3 5]` 上行, `~[5 3 1]` 下行.
琶音的相邻音间隔默认 40 毫秒, 总跨度不超过和弦时值的一半.

## 示例曲谱

- `scores/twinkle.jianpu`: 小星星, 基础旋律.
- `scores/syntax.jianpu`: 八分音符, 附点, 休止, 高低八度与变化音.
- `scores/endings.jianpu`: 反复, 指定次数与第一第二结尾.
- `scores/chord.jianpu`: 块状和弦, 时值后缀, 变化音与高八度.
- `scores/arpeggio.jianpu`: 上行琶音, 下行琶音与块状和弦对比.

## 限制

- 只有一条旋律线, 和弦是同时开始并共享结束点的块状和弦.
- 不支持独立声部, 连音线, 三连音与中途变速变调.
- 音色为带包络的单正弦波; 后续可以考虑 MIDI 或其他音色方案.
