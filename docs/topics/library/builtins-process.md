---
updated: 2026-12-09
---

# ksl 本机命令

一次性启动本机程序并捕获输出.
类型记号见 `docs/topics/library/builtins.md` 第 3 节.

## 1. 命令执行

`program` 与 `args` 分别作为程序名与参数向量传入, `PATH` 从宿主进程继承.
子进程的 stdin 默认关闭; 不提供 PTY 或交互式终端支持.
`stdout` 与 `stderr` 分开捕获, 每路最多 8 MiB.

- `RunCommand[program : string, args : List[string], options : List[CommandOption]] : Result[CommandOutput, CommandError]`
  - 启动并等待程序结束. 非零退出码不是 `Err`, 由 `CommandOutputStatus` 返回.
  - `options` 为空时写 `{}`.
- `CommandOutputStatus[output : CommandOutput] : CommandStatus`
  - 返回退出状态. 正常退出为 `CommandStatus/Exit[code]`, 信号终止为 `CommandStatus/Signal[signal]`.
    Windows 不产生 `Signal`.
- `CommandOutputStdout[output : CommandOutput] : List[u8]`
  - 返回标准输出的原始字节. 需要文本时使用 `DecodeUtf8`.
- `CommandOutputStderr[output : CommandOutput] : List[u8]`
  - 返回标准错误的原始字节. 需要文本时使用 `DecodeUtf8`.

`CommandOutput` 是不透明类型, 不能由用户构造; REPL 只显示 `<CommandOutput>`.

命令选项为内置 Data 类型 `CommandOption`:

- `CommandOption/Cwd[string]`
  - 子进程工作目录. 不存在或不是目录返回 `CommandError/InvalidCwd[path]`.
- `CommandOption/Env[List[Pair[string, string]]]`
  - 在继承宿主环境的基础上覆盖同名变量; 列表内出现同名变量返回 `CommandError/DuplicateEnv[name]`.
- `CommandOption/Input[CommandInput]`
  - 写入标准输入后关闭; 未提供时标准输入关闭.

同一选项只能出现一次; 重复时返回 `CommandError/DuplicateOption[option]`.
`CommandInput` 的变体为 `CommandInput/Text[string]` 与 `CommandInput/Binary[List[u8]]`.
子进程提前退出导致写入标准输入的 `BrokenPipe` 被忽略; 其他写入错误返回 `CommandError/Other[message]`.

命令失败使用内置 Data 类型 `CommandError`, 变体为:
`NotFound[program]`, `PermissionDenied[program]`, `InvalidCwd[path]`,
`DuplicateOption[option]`, `DuplicateEnv[name]`, `OutputTooLarge[stream]`, `Other[message]`.
`OutputTooLarge` 的 `stream` 为 `"stdout"` 或 `"stderr"`; 两路同时超限时报先检测到超限的一路.
超过输出上限时终止子进程, 不返回部分输出.
子进程与读取线程不设独立健康检查; 孙进程长期持有输出管道时, 对应读取线程会持续占用一个阻塞线程.
