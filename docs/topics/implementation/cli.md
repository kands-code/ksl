---
updated: 2026-12-12
---

# ksl 命令行

ksl 的命令行入口, 项目配置, 构建能力与语言服务器.
交互模式见 `docs/topics/implementation/repl.md`,
语言语义见 `docs/topics/language/` 下的各篇,
模块加载见 `docs/topics/language/modules.md`.

## 1. 子命令

命令行以子命令组织, 参数解析由 `ksl-cli` 实现, 帮助与错误信息使用中文.
`ksl` 无参数显示帮助. 源文件扩展名为 `.ksl`.
不支持直接把文件作为首参数, 也不根据扩展名推断子命令.

- `ksl run <文件>` 执行脚本后退出; `ksl run --code <代码>` 直接执行代码.
  `--` 之后的参数作为脚本命令行参数, 由 `Args` 读取.
- `ksl repl [初始化文件]` 进入交互模式, 行为见 `docs/topics/implementation/repl.md`.
- `ksl lex`, `ksl ast`, `ksl cps` 与 `ksl linear` 输出各阶段的中间结果,
  `ksl check` 只做类型检查且无输出.
  `ksl cps` 输出树形续延传递风格 IR, 即 CPS IR; `ksl linear` 输出线性化基本块 IR.
- `ksl lsp` 启动语言服务器, 通过标准输入输出走 LSP.
- `ksl help [命令]` 显示帮助; `-h` 与 `--help` 等价, `-V` 与 `--version` 显示版本.

`run` 与 `repl` 在进程主线程驱动宿主, 检查与调度循环.
网络引擎与工作线程池在其他线程处理 I/O; 图形, 音频与调度逻辑在调度线程执行.
`-w` / `--io-workers <数量>` 指定阻塞 I/O 工作线程数, 默认按 CPU 核数取 4 到 16.

### 1.1 项目配置与模块根

`ksl.toml` 是项目配置文件, 不提供 `--config`, 也不向上搜索.
给出显式文件时, 文件所在目录是配置目录, 只在该目录查找 `ksl.toml`;
`ksl run` 省略文件时, 启动目录是配置目录; `ksl repl` 给出初始化文件时,
初始化文件所在目录是配置目录.
键为 `entry`, `libraries` 与 `extra_args`; 相对路径相对配置文件目录, 允许绝对路径.

- `entry`: 默认入口; `ksl run` 省略文件时使用.
- `libraries`: 外部库文件列表, 库名取文件 stem, 重名报错.
- `extra_args`: 追加在命令行脚本参数之后的参数.

`libraries` 是扁平文件列表. 多文件库用与库同名的索引文件集中导出, 例如 `lib/text/text.ksl`.
`$lib/<库名>` 是外部库导入; 外部库模块之间也使用该形式.
库名不构成 `@Use` 的目录路径.
库文件可以位于配置目录之外; 外部库以索引文件所在目录为库根,
库内相对导入不得越出库根.

- `ksl run [文件]`: 给出文件时, 模块根是被运行文件所在目录;
  省略文件时使用启动目录 `ksl.toml` 的 `entry`, 模块根是 `entry` 所指文件所在目录.
- `ksl check`, `ksl cps` 与 `ksl linear`: 模块根是被检查文件所在目录.
- `ksl lsp`: 启动目录下的文档以启动目录为模块根, 启动目录之外的文档以所在目录为根.
  启动目录根在启动时确定, 配置后来新增或删除需重启服务器.
- `ksl run --code` 与不带初始化文件的 `ksl repl`: 模块根是启动目录, 不读项目配置.
- `ksl repl <初始化文件>`: 模块根是初始化文件所在目录, 并读取同目录的 `ksl.toml`.
  初始化文件不执行 `@Main`, 其中的 `@Window` 不运行.

分析命令与语言服务器按模块根生成根相对模块名, 例如 `proj/lib/a.ksl` 在模块根 `proj` 下是 `lib/a`;
`run` 以文件目录为根, 同一文件是 `a`. 两种上下文不混用.

### 1.2 能力与后端

`ksl-cli` 默认启用 `lsp` 功能. 不需要语言服务器的构建可关闭默认功能:
`cargo build -p ksl-cli --no-default-features`. Android 构建关闭默认功能并启用音频:
`--no-default-features --features audio`.
关闭该功能时, 顶层帮助不列出 `lsp`, 执行 `ksl lsp` 以退出码 2 提示当前构建未启用.

图形与音频能力默认关闭. 构建选项:

- `--features graphics`: 启用图形类型与纯数学; 副作用函数因没有后端而报运行时错误.
- `--features raylib`: 同时启用 raylib 图形后端.
- `--features audio`: 启用音频类型, 函数与 miniaudio 后端.

`--features raylib` 要求本机或 `vendor/` 中有 raylib;
`--features audio` 要求 miniaudio 与 stb_vorbis 源文件, 找不到时构建报错.
音频源文件由 `scripts/fetch-miniaudio.sh` 获取.

`run` 在启用对应后端时注入图形与音频服务; `run --code` 与 `repl`
不注入服务, 以防交互输入中打开窗口或音频设备. 这两种上下文仍按构建能力显示名称,
调用副作用函数时报运行时错误, 纯函数不受影响.

## 2. 退出码与错误报告

程序入口结束后, 运行时终止全部存活任务与未触发的定时器.
入口是根模块的 `@Main`; 没有 `@Main` 时是顶层语句.

- 退出码 0 表示正常, 1 表示错误终止, `@Exit[code]` 可指定其他退出码.
- 命令行用法错误由参数解析器处理, 退出码 2, 与语言退出码无关.
- 各阶段错误带源码位置, 经 annotate-snippets 渲染输出到标准错误.
- 脚本遇首个错误即终止; REPL 出错不退出会话.

## 3. 语言服务器

`ksl lsp` 通过标准输入输出通信, 采用全量文本同步.
发布首个词法, 语法, 加载或类型检查错误; 位置按 UTF-16 码元换算.
文本变更采用防抖: 最后一次变更后停顿 300 毫秒检查,
连续输入时最迟每秒检查一次.
依赖模块未变化时复用上次检查结果; 变化按文件的修改时间与长度判断.
