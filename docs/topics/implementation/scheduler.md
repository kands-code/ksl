---
updated: 2026-12-12
---

# ksl 调度器与 I/O

协作式调度, 线程池, 网络 I/O 与环回收.
IR 形态见 `docs/topics/implementation/ir.md`,
运行时值表示见 `docs/topics/implementation/runtime.md`,
宿主生命周期见 `docs/topics/implementation/architecture.md` 第 4 节.

## 1. 任务模型

协调器是单线程状态机: 在驱动线程上持有任务表, 就绪队列, 定时器, 等待表与收件箱.
用户代码按固定指令预算协作推进. CLI 中驱动线程就是进程主线程.

```rust
struct PreludeTask { machine: Machine, state: PreludeState }
enum PreludeState { Ready, Waiting, Idle }

struct Task {
    handle: Arc<TaskHandle>,
    state: Option<TaskState>,
}
enum TaskState { Ready(Machine), Waiting(Machine) }
```

- 推进时机器由局部变量持有, 任务暂时没有执行状态; 片段结束后按结局重建状态.
  任务仍在表中时, `None` 表示已终止, 机器已释放.
- 挂起原因保存在 `Control::Suspend(Wait)` 中; 协调器读取后登记定时器或 Join 等待, 不复制等待原因.
- 模块顶层语句与 `@Main` 在 `PreludeTask` 中执行; 两次交互输入之间为 `Idle`, 机器保留全局环境.
  Prelude 持有 `PRELUDE_ID` 任务句柄, 顶层 `@Spawn` 的任务以它为父任务.
- 就绪队列只登记就绪任务; 等待与终止的任务不入队.

任务状态转换:

- `Ready` 返回 `Finished`: 转为 `None`.
- `Ready` 返回 `Suspended`: 转为 `Waiting`.
- `Ready` 返回 `Effect`: 转为 `Ready` 或 `Waiting`.
- `Ready` 返回 `Yield`: 仍为 `Ready`.
- `Ready` 片段失败: 转为 `None`.
- `Waiting` 遇到 Channel 就绪, Join 结束或超时: 转为 `Ready`.
- `Waiting` 遇到 I/O 完成: 转为 `Ready`.
- `Waiting` 遇到目标终止或 `@Cancel`: 转为 `None`.

## 2. 调度循环与收件箱

每轮循环依次处理: 收件箱, 到期定时器与延迟消息,
程序结局, 环回收, 然后推进 Prelude 或一个就绪任务.
每次只推进一个片段.

跨线程状态变化只经收件箱进入协调器.

```rust
enum Event {
    Io { task: TaskId, op_id: u64, result: Result<Value, Error> },
    ChannelWake { target: TaskId, channel: Arc<ChannelHandle> },
}
```

I/O 完成与 Channel 唤醒都走该队列.
协调器本地产生的状态变化直接执行, 不入队.
`@Spawn`, `@Cancel` 与 `@SetTimer` 在应用效果时完成.
等待事件时取最近定时器的截止时刻作为超时.

片段结局:

```rust
enum RunOutcome {
    Finished(Value),
    Suspended(Wait),
    Effect(Effect),
    Yield,
}
```

- `Suspended` 携带挂起原因; 协调器登记等待后调用 `park` 写入 `Control::Suspend(wait)`.
- 预算耗尽返回 `Yield`, 任务重新入队.
- 片段内的 panic 转为内部错误, 该任务按失败结束, 不终止进程.

## 3. 效果与 Channel

抽象机直接执行已内部同步的运行时服务; 需要调度器状态的动作返回效果请求.

- `@Send`: 抽象机; Channel 队列在句柄内同步.
- `Print`: 抽象机; 输出服务支持跨线程投递.
- `@Spawn`: 协调器; 分配任务编号与父子关系.
- `@Cancel`: 协调器; 修改取消请求与等待表.
- `@SetTimer` 与 `@CancelTimer`: 协调器; 修改延迟投递堆.
- `SubmitIo`: 协调器; 分配操作编号并登记 I/O 等待.

Channel 由 `ChannelHandle` 内的互斥量保护, 协议如下:

- 发送方追加消息, 若有等待者则取走一个并投递 `ChannelWake`.
- 接收方挂起前先登记等待者, 再检查队列; 队列为空时登记 `Wait::ReceiveChannel`.
- 收到 `ChannelWake` 后, 协调器确认目标任务仍在等待同一 Channel, 再让抽象机重试接收.
- 关闭发送端时若队列为空, 唤醒全部等待者; 关闭接收端时丢弃队列并唤醒全部等待者.
- `SubmitIo` 挂起当前任务; 网络操作的目标句柄随 `Wait::Io` 保存, 在操作完成前作为环回收根.

## 4. 线程池

每个运行时实例拥有自己的阻塞线程池, 网络引擎与标准 I/O 服务,
均按需创建, 随运行时释放.

- 文件, 目录与子进程共用一个阻塞线程池,
  默认线程数按 CPU 核数在 4 至 16 之间取定.
- 阻塞 I/O 线程数可经 `-w` / `--io-workers` 覆盖, 见 `docs/topics/implementation/cli.md` 第 1 节.
- 当前任务挂起, 完成后由协调器唤醒, 不阻塞其他任务.
- 线程池不提供健康检查或强制中断; 长期阻塞的读取或子进程会一直占用一个工作线程.
  调用方应避免无界阻塞, 必要时通过超时或关闭句柄结束等待.

取消只停止等待当前操作, 不保证停止已经开始的阻塞工作:

- 网络操作从引擎等待队列移除; 关闭句柄时唤醒等待中的操作.
- 文件操作无法中断; 子进程取消时终止子进程. 完成后结果由协调器丢弃.
- 标准输入请求使用协作式取消标记; 行读取取消后把已读内容退回缓冲,
  终端块读取在当前阻塞读取返回后结束.
- 任务结束与 `@Cancel` 使用同一套取消入口.

标准输入由专用输入线程串行处理.
标准输入不是终端时由预读线程按字节缓冲, 缓冲上限 4 KiB, 按未读取字节计;
单行自身超过上限时允许超限读完. 行读取与块读取共用该缓冲.
终端按键与终端块读取由输入线程直接读取.
输入请求取消不丢行.

终端所有权由输入线程统一管理, 包括原始模式, 终端事件源与 bracketed paste.
原始模式按任务记录持有者与嵌套层数; `@WithRawMode` 获取与释放租约,
任务结束时强制释放. 非原始模式下 `ReadLineFromStdio` 按行读取;
`ReadKey` 与终端上的 `ReadChunkFromStdio` 要求当前任务持有租约.

## 5. 环回收

常规释放由 `Arc` 引用计数完成, 显式标记清扫只处理不可达环.

- 安全点只有一个条件: 调度循环不在推进片段.
- 依据是不可变容器值与标量无法独立成环; 环经过 `Closure` 的捕获向量,
  `TaskHandle` 的终止结果或 Channel 队列.
- 清扫对不可达闭包清空捕获, 对不可达任务句柄清空终止结果;
  环被截断后由引用计数释放.
- 仅由 Channel 队列中的端点形成的自环不在回收范围内. 例如递归 Data 字段持有同一 Channel 的
  `Sender` 或 `Receiver` 时, 释放全部语言层端点后仍会保留该 Channel.
- 捕获向量使用可清空的内部结构.
- 候选对象以弱引用登记; 标记从调度器状态与宿主根作用域出发.
- 模块运行缓存导出值由宿主持有根作用域, 缓存提交时同步替换.
- REPL 每次输入开始时收集; 调度循环顶部在新登记候选对象达到阈值时收集.
  阈值默认 4096, 并随存活候选规模自适应上调; 实际触发值不低于两者较大者.
  阈值可调, 0 关闭自动收集.
- 执行中途收集使用根作用域: 回滚快照由检查点自带, 模块基环境与已执行模块的导出值
  由 RAII 守卫登记与注销.
- 不做移动或压缩, `Value` 表示不变.
- I/O 结果只包含标量, 字符串, 容器与不透明句柄, 不形成环; 未处理的完成事件不是根.

## 6. 关闭与约束

协调器判断死锁时, 就绪任务, 线程池工作, 定时器与未处理事件都计为活动.
只有全部任务等待且不存在任何唤醒来源时, 才报告死锁.

- 模块初始化结束时取消本次模块初始化启动且未 `@Detach` 的任务.
- 每次输入, 加载或运行是一个执行作用域; 成功结束时取消 Prelude 直接启动且未 `@Detach` 的任务;
  失败时取消该作用域启动的全部任务与定时器, 包括已 Detach 的任务.
- 程序结束或会话结束时终止全部任务与定时器.

关闭顺序:

1. 终止全部任务, 取消 Prelude 与任务可取消的等待, 清空定时器.
2. 冲刷输出并恢复终端.
3. 释放调度器状态.
4. 释放 I/O 线程池与服务线程.

原生原语在一次片段内完成, 指令预算只按 IR 指令计数, 不随输入规模增长.
遍历整个容器的原语会独占调度线程, 期间定时器, I/O 完成投递与环回收都被推迟.
长工作应由调用方拆分.

## 7. 网络 I/O 实现

网络 I/O 由运行时拥有的网络引擎执行; 语言层句柄只持有连接编号与关闭标志.
会等待的网络原语提交操作后挂起任务, 完成事件经收件箱返回.

- 监听器由 socket2 创建; 非 Windows 平台开启地址复用. 引擎线程用 mio 处理事件与截止时刻.
- 等待中的网络操作在 `Wait::Io` 的根中持有目标句柄, 句柄不会在操作完成前释放.
- 默认超时是从提交开始的总时限; `ReadExactFromSocket`, `ReadAllFromSocket` 与 `ReadLineFromSocket` 在每次等待后重新计时.
- 每个套接字分别串行化读与写; 读操作共享内部读缓冲.
- 套接字始终登记读与写兴趣; 提交操作时先立即尝试, 未完成时等待事件.
- `CloseSocket` 与句柄释放设置关闭标志, 通知引擎关闭底层套接字,
  并以 `SocketError/Closed` 唤醒挂起操作.
- 调度器终止等待中的任务时通知引擎移除对应操作.
- 监听器只接受显式 IP 字面量; 主机名解析与 TLS 不在范围内.
