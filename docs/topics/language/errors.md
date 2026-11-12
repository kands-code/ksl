---
updated: 2026-12-09
---

# ksl 错误处理

ksl 的错误目录, 错误作用域与主动中断机制.
内置领域错误类型见 `docs/topics/library/builtins-stdio.md`, `docs/topics/library/builtins-files.md`,
`docs/topics/library/builtins-process.md` 与 `docs/topics/library/builtins-time.md`,
退出原因见 `docs/topics/language/concurrency.md` 第 2 节.

## 1. 错误目录

词法, 语法, 模块, 类型检查与运行时五类错误归入同一目录, 每种错误有所属阶段与规范标题.
阶段分为 `lex`, `parse`, `module`, `check` 与 `runtime`.
内部错误即实现缺陷, 没有阶段, 单独渲染.
错误目录与渲染由 `ksl-diagnostics` 维护, 不依赖前端或运行时.

- 阶段由过程宏按 `#[phase(阶段)]` 标注生成; 标题与详情由人工维护.
- 变体在枚举中按逻辑归类排列; 插入新变体不影响其他种类.
- 阶段用于报告与编辑器分组; 具体错误种类不是稳定契约, 测试按 `ErrorKind` 断言.
- 词法阶段按字符, 字符串, 数字与格式化字符串分组.
- 语法阶段按记号与结构, 特殊形式, 位置规则分组.
- 模块阶段按类别分组: 路径, 读取与加载, 导入, 导出, 模块级形式与模块内置.
- 类型检查阶段按类别分组: 类型, 名字与绑定, 模式与分支, Data 访问与声明, 任务与 Channel, 值与显示, 容器.
- 运行阶段按类别分组: 用户主动中断, 数值与算术, 容器与索引, 调度与等待, 时间与日期.
- 类型检查阶段区分具体类型冲突与推断期冲突:
  具体类型冲突报 `TypeMismatch`, 标题为类型不符;
  推断期冲突报 `InferMismatch`, 标题为推断类型不符, 消息中的 `_` 表示未能确定的类型.

报告形态为 `error[阶段]: 标题` 加具体消息与源码片段.
编辑器诊断的分类码为 `阶段/种类名`, 例如 `check/TypeMismatch`.
渲染由 annotate-snippets 完成, 实现只提供位置与消息.
标题说明错误类别; 具体消息只写与标题不同的差异, 不重复标题,
建议性内容使用诊断的 note 行.

类型名按出错模块的可见名显示; 没有可见名时使用真实身份名.
类型不可见是例外: 只显示声明名, 不显示模块路径.
具体消息中的类型名使用源码写法, 例如 `string`, `List[u8]` 与 `Shape`,
中文只用于解释语义.

## 2. 失败表达

内置错误, 包括类型错误, 溢出与未绑定名字等, 不可恢复, 也不能由语言机制捕获.
可能的失败用 `Result` 表示, 可能的缺失用 `Option` 表示.

领域错误用 Data 值表示, 可失败操作的返回类型使用 `Result[T, E]`.

- 文件, 目录与文件句柄的失败用内置 Data 类型 `FileError`.
- 标准输入与终端操作的失败用内置 Data 类型 `StdioError`.
- 数字解析的失败用内置 Data 类型 `NumberParseError`; UTF-8 解码的失败用 `Utf8Error`.
- 网络与时间族的失败原因分别使用 `SocketError` 与 `TimeError`,
  见 `docs/topics/library/builtins-network.md` 与 `docs/topics/library/builtins-time.md`.
- 正则编译的失败使用 `RegexError`, 见 `docs/topics/library/builtins-regex.md` 第 5 节.
- 本机命令执行使用 `CommandError`, 见 `docs/topics/library/builtins-process.md`.
- 图形与音频能力的可恢复失败分别使用 `GraphicsError` 与 `AudioError`;
  其余失败按运行时错误处理. 见 `docs/topics/library/builtins-graphics-values.md`
  与 `docs/topics/library/builtins-audio.md`.
- `Option` 与 `Result` 的构造器, 即 `Option/Some`, `Option/None`, `Result/Ok`, `Result/Err`,
  可以在源码中构造, 属内置泛型构造器, 与用户 `Data` 构造器同形.

## 3. 错误作用域

任务内的运行时错误只终止该任务; 未被 `@Join` 观察时输出诊断.
程序根内的运行时错误终止整个程序. 程序根是执行模块顶层与 `@Main` 的 Prelude 任务.

所有任务都在等待, 且没有 I/O, 定时器或待处理事件时, 调度器报告 `Deadlock` 运行时错误.

## 4. 主动中断

四个特殊形式供程序显式声明失败, 信息字符串不可省略.

- `@Assert[条件 : bool, 信息 : string]` 条件为真则通过并给出 nil, 为假则断言失败.
  通过时执行继续, 因此其类型不是 never; 不可达分支的意图用 `@Unreachable` 表达.
- `@Panic[信息 : string]`, `@Todo[信息 : string]` 与 `@Unreachable[信息 : string]` 类型为 never,
  执行到即失败.
- 后三者在错误目录中各自独立成类, 与断言分开.
- 断言的信息字符串只在失败路径求值.

失败不可恢复, 作用域与其他运行时错误一致:
任务内只终止该任务, 退出原因为 `Failed[说明]`, 说明即错误标题;
程序根内终止程序.

## 5. 程序退出

`@Exit[code : u8]` 是特殊形式, 类型为 never, 终止程序并以指定码退出.

- 退出码写作 u8, 例如 `@Exit[0u8]`.
- 0 表示正常, 1 表示错误终止, 其余由程序自定义.
- 退出消息由 `Print` 写出.
- 只能出现在执行上下文的顶层控制流中, 包括 `@Block`, `@If`, `@Which` 与 `@Match` 分支;
  作为最后一条形式时可以省略分号.
- `@Main` 体, REPL 输入与 `run --code` 属于执行上下文.
- `@Exit` 不能穿过函数边界: 模块顶层与任何 `@Fn` / `@Def` / `@Fix` 体内在检查阶段报错.
  任务由函数或其它可调用值启动, 同样受函数边界限制, 因此任务内不能使用 `@Exit`.
