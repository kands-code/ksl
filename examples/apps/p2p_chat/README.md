# 点对点聊天

纯文本 TCP 聊天示例, 演示模块导出, 套接字读写, 终端输入与任务分工.

## 目录

```text
examples/apps/p2p_chat/
├── lib/chat.ksl    聊天事件, 握手, 终端输入与协调者
├── main.ksl        参数解析, 连接建立与握手
├── ksl.toml        项目配置
└── README.md
```

## 运行

从仓库根目录打开两个终端:

```bash
# 终端一
cargo run -p ksl-cli -- run examples/apps/p2p_chat/main.ksl -- listen 9000 alice

# 终端二
cargo run -p ksl-cli -- run examples/apps/p2p_chat/main.ksl -- connect 9000 bob
```

示例需要标准输入与标准输出都是终端; 不满足时打印说明并以退出码 2 结束.
示例只使用 `127.0.0.1`, 明文传输, 不做加密.

## 操作与显示

- Enter 发送当前输入行, Backspace 删除末尾字符, Ctrl-C 离开, 空行 Ctrl-D 离开.
- 输入行只支持末尾追加与退格, 不支持光标移动.
- 本端输入行位于最后一行, 以昵称作提示符, 例如 `alice> `.
- 对端消息带发送方昵称, 例如 `[bob] hello`.
- 对端消息到达时, 先清掉输入行, 在上方打印消息, 再重绘提示符与未发送内容.

## 结构

- `lib/chat.ksl` 声明事件类型, 导出 `usage`, `handshake` 与 `runChat`.
- `main.ksl` 解析命令, 端口与昵称, 建立连接后完成握手, 再启动协调者.
- 握手: 双方各发一行昵称, 收到对端昵称后才开始聊天.
- 终端输入任务持有原始模式, 用 `ReadKey` 逐键读取, 把按键事件写入 Channel.
- 协调者维护未发送的输入行, 负责重绘, `WriteLineToSocket` 与对端消息显示.
- 套接字读任务用 `ReadLineFromSocket` 按行读取; 空闲超时只表示暂时没有消息, 继续等待.
- 两个任务把事件写入同一条 `Event` Channel, 协调任务只接收这一条事件流.
- 消息循环用 `@Def` 递归.
