# 点对点聊天

纯文本 TCP 聊天示例, 演示模块导出, 套接字读写与任务分工.

## 目录

```text
examples/apps/p2p_chat/
├── lib/chat.ksl    聊天事件, 握手, 读写任务与协调者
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

昵称随命令行给出. 输入一行后按 Enter 发送, Ctrl-D 离开.
示例只使用 `127.0.0.1`, 明文传输, 不做加密.

## 显示

- 本端输入以昵称作提示符, 例如 `alice> `; 输入内容回显在提示符之后.
- 对端消息带发送方昵称, 例如 `[bob] hello`.

## 结构

- `lib/chat.ksl` 声明事件类型, 导出 `usage`, `handshake` 与 `runChat`.
- `main.ksl` 解析命令, 端口与昵称, 建立连接后完成握手, 再启动协调者.
- 握手: 双方各发一行昵称, 收到对端昵称后才开始聊天.
- 协调者持有套接字, 启动标准输入读任务与套接字读任务.
- 标准输入读任务使用 `ReadLineFromStdio[Stdin[]]` 按行读取; 提示由程序先写到标准输出.
- 套接字读任务用 `ReadLineFromSocket` 按行读取; 空闲超时只表示暂时没有消息, 继续等待.
- 两个读任务把事件写入同一条 `Event` Channel, 协调任务只接收这一条事件流.
- 协调任务负责 `WriteLineToSocket` 与 `Print`; 消息循环用 `@Def` 递归.
