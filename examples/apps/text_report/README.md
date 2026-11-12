# 文本报表

读取一个文本文件, 通过外部库 `$lib/text_stats` 统计行数, 单词数与字符数, 并附上文件字节数.

## 运行

从仓库根目录执行:

```bash
cargo run -p ksl-cli -- run examples/apps/text_report/main.ksl -- examples/apps/text_report/data/notes.txt
```

也可以进入项目目录, 省略文件时使用 `ksl.toml` 的 `entry`:

```bash
cd examples/apps/text_report
cargo run -p ksl-cli -- run -- data/notes.txt
```

输出:

```text
notes.txt: 4 lines, 5 words, 32 chars,       32 bytes
```

不带路径时打印用法. 文件不存在或没有读取权限时只打印简短错误, 不中断示例.
