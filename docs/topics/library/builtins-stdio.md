---
updated: 2026-12-09
---

# ksl 标准流与终端

ksl 的输出, 标准输入, 终端按键, 原始模式与环境参数.
类型记号见 `docs/topics/library/builtins.md` 第 3 节.
文件与目录见 `docs/topics/library/builtins-files.md`.
格式化字符串的规则见 `docs/topics/language/syntax.md` 第 4.4 节至第 4.7 节.
I/O 的执行模型见 `docs/topics/implementation/scheduler.md`.

## 1. 输出

输出统一为格式化字符串.
`Print` 与 `PrintError` 经 I/O 服务异步写出, 请求按提交顺序执行;
服务在应答输入请求前先冲刷已有输出, 先提示再读输入的程序能立刻看到提示.

- `Print[text : string] : nil`
  - 原样写到标准输出, 不追加换行.
    需要换行时在字符串中写 `\n`; 原始模式下写 `\r\n`.
- `PrintError[text : string] : nil`
  - 原样写到标准错误, 不追加换行.

`Print` 尽力而为, 遇到管道关闭静默结束.
需要确认写出结果的程序使用显式写入.

显式写入返回 `Result[nil, StdioError]`:

- `WriteStringToStdio[stdio : Stdio, text : string]` 写出文本.
- `WriteBytesToStdio[stdio : Stdio, bytes : List[u8]]` 写出原始字节.
- `WriteLineToStdio[stdio : Stdio, text : string]` 写出文本并追加一个换行.
- `FlushStdio[stdio : Stdio]` 冲刷已排队输出; 对 `Stdin[]` 为空操作.

写入方向不符时返回 `Err[StdioError/NotWritable[]]`, 管道关闭返回 `Err[StdioError/BrokenPipe[]]`.
显式写入在每次调用后立即冲刷, 以便同步报告写出错误.

## 2. 标准流与终端能力

`Stdin[]`, `Stdout[]`, `Stderr[]` 返回进程级单例 `Stdio` 句柄.
标准流不提供关闭, 需要冲刷时使用 `FlushStdio`.

- `IsTerminal[stdio : Stdio] : bool`
  - 句柄是否连接终端.
- `TerminalSize[stdio : Stdio] : Result[Pair[u64, u64], StdioError]`
  - 终端尺寸, 依次为列数与行数. 句柄不是终端时返回 `Err[StdioError/NotATerminal[]]`.

## 3. 标准输入

标准输入按行或按块读取, 不做行编辑, 也不写提示; 提示由调用方先写出.
读取请求由输入服务按 FIFO 串行处理, 取消时从队列移除.

- `ReadLineFromStdio[stdio : Stdio] : Result[Option[string], StdioError]`
  - 读一行并去掉行尾. `Ok[Some[line]]` 为一行, `Ok[None[]]` 为 EOF.
    读取方向不符返回 `Err[StdioError/NotReadable[]]`.
    原始模式期间返回 `Err[StdioError/RawModeActive[]]`.
    输入不是有效 UTF-8 时返回 `Err[StdioError/Other[message]]`.
- `ReadChunkFromStdio[stdio : Stdio, size : u64] : Result[Option[List[u8]], StdioError]`
  - 读一块字节, `size` 必须大于 0, 否则报 `CountOutOfRange`.
    有数据即返回, 至多 `size` 字节; `Ok[None[]]` 为 EOF.
    标准输入不是终端时由预读线程供数.
    终端上要求当前任务持有原始模式, 否则报 `RawModeRequired` 或 `RawModeHeld`.
- `ReadKey[stdio : Stdio] : Result[KeyEvent, StdioError]`
  - 读一个按键. 标准输入不是终端或句柄不是终端时返回 `Err[StdioError/NotATerminal[]]`.
    当前任务未持有原始模式时报 `RawModeRequired`; 其他任务持有时报 `RawModeHeld`.
    只返回按下与重复的按键; 松开事件, 鼠标, 焦点, 尺寸与未支持的按键被跳过.

`ReadKey` 与 `ReadChunkFromStdio` 共用终端输入; 同一原始模式作用域内混用由调用方负责.

## 4. 原始模式与按键

原始模式是终端设备的全局状态, 同一时刻只有一个持有任务.
持有期间终端按键即时送达, 不被行规程回显, 也不按行缓冲.

- `@WithRawMode[stdio : Stdio, body] : Result[R, StdioError]`
  - 获取原始模式租约后在原始模式下求值 `body`, 返回 `Ok[body]`.
    多条语句用 `@Block`.
    同一任务可重入; 子任务不继承租约, 持有者独占终端输入.
    句柄不是终端或标准输入不是终端时返回 `Err[StdioError/NotATerminal[]]`,
    其他任务持有时返回 `Err[StdioError/RawModeHeld[]]`; 获取失败时 `body` 不执行.

租约在作用域正常结束时释放; 任务取消, 失败或结束时由运行时释放, 宿主退出时兜底恢复.
`EnterRawMode` 与 `ExitRawMode` 不暴露.
原始模式下终端不回显, 也不把换行转换为回车换行, 输出须自行写出 `\r\n`.

按键事件是内置 Data 类型 `KeyEvent`, 变体为:
`Char[char]`, `Ctrl[char]`, `Alt[char]`, `F[u8]`,
`Enter[]`, `Escape[]`, `Backspace[]`, `Tab[]`, `BackTab[]`,
`Up[]`, `Down[]`, `Left[]`, `Right[]`, `Home[]`, `End[]`,
`PageUp[]`, `PageDown[]`, `Delete[]`, `Insert[]`.

修饰键合并到变体; Ctrl 与 Alt 同时按下时按 Ctrl 处理;
字母的 Shift 已体现在字符大小写中, Shift+Tab 单独表示为 `BackTab[]`.

## 5. 错误

标准输入与终端操作使用内置 Data 类型 `StdioError`, 变体为:
`NotReadable[]`, `NotWritable[]`, `NotATerminal[]`, `RawModeRequired[]`,
`RawModeHeld[]`, `RawModeActive[]`, `BrokenPipe[]`, `Unavailable[]` 与 `Other[message]`.

## 6. 环境与参数

- `Args[] : List[string]`
  - 返回命令行参数; 无参数时为空列表.
    启动后参数由全部任务共享, 任务内读取结果与程序根一致.
- `GetEnv[name : string] : Option[string]`
  - 返回环境变量; 未设置时返回 `Option/None[]`.
