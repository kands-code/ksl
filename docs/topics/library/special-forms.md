---
updated: 2026-12-12
---

# ksl 特殊形式

ksl 的核心, 并发与图形特殊形式. 操作数形状与结果类型在此.

容器相关的特殊形式见 `docs/topics/library/builtins-list.md` 与 `docs/topics/library/builtins-dict-set.md`;
Option 与 Result 的操作见 `docs/topics/library/builtins-option-result.md`;
类型记号见 `docs/topics/library/builtins.md` 第 3 节.

## 1. 绑定与作用域

- `@Let[target, value] : nil`
  - 绑定变量. 目标为名字, `名字 : 类型`, `_`, Pair 解构 `(a, b)`
    或单变体 Data 解构 `类型/构造器[字段...]`; 标注可省略.
    解构叶子只接受名字, 带标注的名字与 `_`, 不支持嵌套;
    Data 类型必须在当前环境中可见. 值只求值一次.
    同一目标内的绑定名不得重复, 新绑定遮蔽外层同名绑定.
- `@Block[statements...] : T`
  - 作用域块. 块内新定义对外层不可见; 空块为 nil.
    T 为最后一条语句的类型.

## 2. 条件分支

- `@If[condition : bool, then, else] : T`
  - 条件分支. 条件必须为 bool; 两个分支与结果共享同一类型变量.
    有期望类型时, 结果先与期望统一.
- `@Which[{(condition : bool, value), ...}, fallback] : T`
  - 多路条件分支. 条件从左到右求值, 命中第一项为真的分支;
    没有命中时求值 fallback. fallback 必填.
    各分支值与 fallback 共享同一类型变量; 有期望类型时, 结果先与期望统一.
    空分支表结果为 fallback; 条件为字面量 `true` 或 `false` 时报错.

## 3. 函数

- `@Fn[[parameters...] : R, body] : Fn[[...] : R]`
  - 匿名函数. 参数类型与返回类型必须标注; 不自递归.
- `@Def[name, [parameters...] : R, body] : nil`
  - 具名函数定义. 值为 nil; 默认自递归.
- `@Fix[definitions...] : nil`
  - 互递归定义组. 只接受具名 `@Def`; 组内名字相互可见; 空组视为 nil.

## 4. 数据类型与匹配

- `@Data[name, variants] : nil`
  - 声明 Data 类型. 仅限顶层; 至少要有一个变体.
- `@Match[value, branches] : T`
  - 按变体分派. 分支形如 `(模式, 结果)`; 匹配必须穷尽.
- `@DataGet[value, index : u8] : T`
  - 按位置读取单变体 Data 的字段. 下标必须是 u8 字面量; 多变体报错.

## 5. 退出与主动中断

- `@Exit[code : u8] : never`
  - 终止程序并以指定码退出. 只能出现在 `@Main`, REPL 输入与 `run --code`
    的顶层控制流中, 不能穿过函数边界.
- `@Assert[condition : bool, message : string] : nil`
  - 条件为真则通过, 为假则断言失败.
- `@Panic[message : string] : never`
  - 主动失败.
- `@Todo[message : string] : never`
  - 主动失败, 标记未完成.
- `@Unreachable[message : string] : never`
  - 主动失败, 标记不可达.

## 6. 模块

- `@Export[items...] : nil`
  - 声明导出条目. 只能出现在顶层; 条目为名字或 `^类型`; 重命名配对只用于 `@Use`.
- `@Use[{items...}, path : string] : nil`
  - 导入模块条目. 只能出现在顶层; 模块路径相对当前模块文件所在目录.

## 7. 模块入口

- `@Main[statements...] : nil`
  - 模块入口声明. 不是值; 不能绑定, 传递或导出.
  - 只在模块顶层出现一次; 语句位置与 `@Block` 相同.
  - 只有根模块的入口执行; 依赖模块的入口只检查.
  - `@Main` 体是执行上下文, 允许 `@Detach`, `@Exit` 与 `@Window`.

## 8. 图形窗口

图形能力未启用时, 本节形式不可用. 窗口是作用域形式, 不是内置函数.
窗口状态, 帧边界, 输入, 绘制与资源函数见
`docs/topics/library/builtins-graphics-window.md`.

- `@Window[width : i32, height : i32, title : string,
  options : List[WindowOption], body : T] : Result[T, GraphicsError]`
  - 打开单个窗口, 执行 `body`, 正常返回后关闭窗口.
  - 打开失败返回 `Result/Err`, `body` 不执行; 成功时返回 `Result/Ok[body值]`.
  - 只能直接出现在 `@Main` 体中, 不能穿过函数或闭包边界.

帧边界由内置函数 `BeginFrame[]` 与 `EndFrame[]` 管理, 见
`docs/topics/library/builtins-graphics-window.md` 第 1 节.

## 9. 任务与 Channel

任务, Channel 与 `@Main` 的语义见 `docs/topics/language/concurrency.md`.

- `@Spawn[func : Fn[[...] : R], args...] : Task[R]`
  - 启动任务. 返回值是任务句柄; 任务隶属于当前任务.
  - `func` 可以是闭包或内置函数.
- `@Detach[task : Task[R]] : nil`
  - 让任务脱离父任务; 父任务结束不再取消它.
- `@Join[task : Task[R]] : Result[R, ExitReason]`
  - 等待任务结束; 正常返回 `Ok[返回值]`, 取消或失败返回 `Err[ExitReason]`.
- `@Cancel[task : Task[R]] : bool`
  - 请求取消任务; 返回目标此前是否仍在运行.
- `@Channel[] : Pair[Sender[T], Receiver[T]]`
  - 建立 MPMC Channel; `T` 由绑定标注或期望类型确定.
- `@Send[sender : Sender[T], message : T] : Result[nil, ChannelError]`
- `@Receive[receiver : Receiver[T], timeout : Option[u64]] : Result[Option[T], ChannelError]`
  - 超时为 `None[]` 表示无限等待, `Some[0]` 为非阻塞轮询.
- `@Close[sender : Sender[T]] : nil` 与 `@Close[receiver : Receiver[T]] : nil`
  - 关闭端点, 幂等.
- `@SetTimer[sender : Sender[T], message : T, delay : u64] : Option[u64]`
  - 延迟 delay 毫秒后投递消息; 返回定时编号, 目标不可写时返回 `None[]`.
  - 定时器保留发送端副本, 触发或取消后释放.
- `@CancelTimer[id : u64] : bool`
  - 取消尚未触发的延迟消息; 仅创建者可取消, 已投递的无法撤回.
  - 取消或触发后释放定时器持有的发送端副本.
- `@Sleep[millis : u64] : nil`
  - 挂起当前任务指定毫秒.
