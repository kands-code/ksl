# ksl

ksl 是一个个人编程语言项目, 语法采用 Wolfram Language 风格的前缀调用, 使用 Rust 实现.
语言规则与实现见 `docs/topics/`, 文档入口见 `docs/about.md`, 协作者约束见 `AGENTS.md`.
未实现方向, 已确定的变更与待确认事项见 `docs/roadmap.md`.

## 快速开始

```sh
cargo build -p ksl-cli
cargo run -p ksl-cli -- run examples/language/values.ksl
cargo run -p ksl-cli -- repl
```

`cargo test` 运行默认成员的测试; `cargo test --workspace` 包含全部 crate.

## crate 组成

- `ksl-base`: 名字, 源码区间, 类型表示, 失败类别与格式化规则.
- `ksl-catalog`: 内置函数元数据, 内置 Data 类型表, 特殊形式, 操作, 类型与保留名.
- `ksl-macros`: 过程宏, 生成错误阶段分类.
- `ksl-diagnostics`: 错误目录, 错误阶段与诊断渲染.
- `ksl-plan`: 执行计划数据, 线性指令与执行视图.
- `ksl-typed`: 带类型的 AST 接口与 `CheckedProgram`.
- `ksl-frontend`: 词法, 语法, AST 与类型检查.
- `ksl-compile`: 模块加载, 链接, 检查缓存与模块接口.
- `ksl-ir`: CPS 树 IR, 线性 IR, 降级与线性化.
- `ksl-value`: 值表示, 宿主资源接口与闭包.
- `ksl-raylib-sys`: raylib C 接口声明与链接.
- `ksl-miniaudio-sys`: miniaudio C shim 与链接.
- `ksl-graphics`: 图形能力的纯值, 纯数学, 内置函数, 服务与 raylib 后端.
- `ksl-audio`: 音频能力的服务, 内置函数与 miniaudio 后端.
- `ksl-io`: 文件, 子进程, 网络, 终端, 时间与正则.
- `ksl-runtime`: 执行计划上的抽象机, 任务调度与内置函数.
- `ksl-host`: 宿主状态, 模块执行与交互会话.
- `ksl-cli`: 命令行工具, 提供脚本执行, 交互模式与各阶段调试输出.
- `ksl-bench`: 进程内基准; 使用 criterion, 不参与语言构建.
- `ksl-treesitter`: tree-sitter 语法与编辑器查询.
- `xtask`: 仓库维护任务, 生成编辑器名单并检查示例程序.

图形与音频能力默认关闭. 图形后端需要本机或 `vendor/` 中有 raylib;
音频后端需要 miniaudio 与 stb_vorbis 源文件, 首次构建前运行:

```sh
scripts/fetch-miniaudio.sh
```

启用方式:

```sh
cargo build -p ksl-cli --features raylib
cargo build -p ksl-cli --features audio
cargo build -p ksl-cli --features raylib,audio
```

## 示例

`examples` 中的程序可直接用 `ksl run` 执行, 列表与运行方式见 `examples/README.md`.

## 开发

- 格式化 Rust: `cargo fmt --all`
- 检查 Rust: `cargo clippy --workspace --all-targets`
- 运行测试: `cargo test --workspace`
- 进程内基准: `cargo bench -p ksl-bench`
- 整进程基准: `bench/run.sh`
- 检查 C 源文件格式: `scripts/check-c.sh`
- 生成编辑器名单: `cargo xtask gen-lists`
- 检查 Markdown, JSON, JS, TOML 与注释标点: `scripts/check-docs.sh`
- 就地格式化文档: `scripts/check-docs.sh --fix`
- 检查示例与基准: `cargo xtask check-programs`
- 安装提交与推送钩子: `scripts/install-hooks.sh`
