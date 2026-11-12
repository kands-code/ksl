---
updated: 2026-12-12
---

# 基准

用 [hyperfine](https://github.com/sharkdp/hyperfine) 测量 ksl 程序的运行时性能,
用于展示当前性能与发现不可接受的性能退步.
每个用例是一个 `.ksl` 程序, 文件头的 `# @result` 给出期望输出,
`run.sh` 在测量前先运行一次, 校验输出.

## 1. 运行

```bash
cargo build --release -p ksl-cli
bench/run.sh
```

运行前需要安装 hyperfine 与 jq. 默认预热 3 次, 测量 10 次.
测量与预热次数可通过 `--runs` 与 `--warmup` 调整.

```bash
bench/run.sh --runs 20 --warmup 5
bench/run.sh --out bench/results/before-change
bench/run.sh --baseline bench/results/before-change
bench/run.sh --no-baseline
```

`--baseline` 接受结果目录或其中的 `summary.tsv`.
未指定时默认与 `bench/results/latest.tsv` 比较; 没有上次结果时只展示本次数据.
`--no-baseline` 关闭默认比较.

被测二进制默认为 `target/release/ksl`, 可用环境变量 `KSL_BIN` 覆盖.

结果目录包含:

- `report.md`: 可读报告, 按用例列出墙钟耗时中位数与峰值内存.
- `summary.tsv`: 报告数据的机器可读副本, 供基线比较使用.
- `json/`: hyperfine 原始 JSON, 仅在指定 `--json` 时保留.

脚本同时把最新报告与摘要写到 `bench/results/latest.md` 与 `bench/results/latest.tsv`.
报告中的百分比是相对基线的耗时变化, 正数表示变慢.

## 2. 用例

启动与调用:

- `startup`: 进程启动与最小脚本编译; 1 条输出.
- `call_tail`: 尾递归调用, 续延链不增长; 600000 层.
- `call_deep`: 非尾递归调用, 续延帧在堆上累积; 400000 层.

列表:

- `list_build`: `@ListAppend` 逐个追加; 450000 个元素.
- `list_get`: `@ListGet` 顺序扫描; 10000 个元素, 40 轮.
- `list_map`: `@ListMap` 闭包映射; 600000 个元素.
- `list_fold`: `@ListFold` 闭包折叠; 800000 个元素.
- `list_filter`: `@ListFilter` 闭包过滤; 600000 个元素.
- `list_sort`: `@ListSort` 闭包比较; 60000 个键.

字典与集合:

- `dict_put`: `@DictPut` 逐个写入; 300000 个键.
- `dict_get`: 写入后 `@DictGet` 读取; 100000 个键, 2 轮.
- `set`: `@SetFromList` 构造后 `@SetHas` 查询; 100000 个元素, 3 轮.

Data:

- `match`: Data 构造与 `@Match` 变体匹配; 200000 个值.

字符串与正则:

- `string_words`: 拆词, 大写映射与 `StringJoin`; 30000 行.
- `string_replace`: `StringReplaceAll` 字面量替换; 300000 次.
- `string_chars`: `StringToChars` 与 `CharsToString` 往返; 6710000 个字符.
- `regex`: `RegexFindAll` 查找全部匹配; 200000 个匹配.

环回收与并发:

- `gc_closure`: 临时闭包登记与环回收; 200000 个闭包.
- `spawn`: `@Spawn` 与 `@Join` 任务生命周期; 80000 个任务.
- `channel`: Channel 消息与服务任务; 100000 条消息.
- `timer`: `@SetTimer` 延迟投递; 80000 条消息.
- `timeout`: `@Receive` 的 `Some[0]` 轮询; 150000 次.

`startup` 只启动进程并编译一个最小脚本, 用于观察固定开销.
其余用例包含必要的准备步骤, 例如 `dict_get` 先写入 100000 个键, 再读取两轮;
规模描述主导路径, 准备步骤也计入耗时.

## 3. 测量约定

- hyperfine 测量整个进程, 含启动, 编译与退出.
  用例的实际工作约 60 到 120 毫秒, 启动与编译开销在整体中占比较小.
- 每个用例取墙钟耗时中位数, 避免偶发调度抖动影响结论.
  峰值内存取各次测量的中位数.
- 用例只覆盖运行时. 文件, 子进程, 网络, 图形与音频受系统调用, 外部设备或显示环境
  影响较大, 不进入基准.
- 结果只在同一台机器与同一构建配置下可比.
  更换机器, 分配器或 release 配置后需重新测量.
- 不设自动阈值. 判断回归时, 对比同一用例在改动前后的中位数,
  并留意多次运行之间约百分之几的波动.
