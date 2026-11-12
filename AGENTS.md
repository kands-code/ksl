# AGENTS.md

ksl 是一个个人编程语言项目, 语法采用 Wolfram Language 风格的前缀调用, 使用 Rust 实现.
crate 组成见 `README.md`, 文档入口见 `docs/about.md`.
语言规则与实现见 `docs/topics/`, 未实现方向, 已确定的变更与待确认事项见 `docs/roadmap.md`.

## 约束

1. Rust workspace, 最新 Nightly, 最低支持 1.100.0, edition 2024.
2. 质量优先级: 可维护性 > 可读性 > 性能. 非优化阶段不做性能取舍.
3. 检查: `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `scripts/check-docs.sh`,
   `cargo xtask check-programs`, `scripts/check-c.sh` 与 `cargo test --workspace`.
   rustfmt 与 clippy 的问题优先自动修复. 工程约定见 `docs/topics/implementation/engineering.md`.
4. 测试遵循最小原则, 仅作为排错手段, 不以数量作为指标.
   功能测试优先写成 `crates/ksl-runtime/tests/scripts/` 下的 `.ksl` 用例;
   只有被断言的数据在 ksl 源码层面不可见时才写 Rust 测试.
   平台相关或脚本运行器无法表达的行为也可以放在 Rust 集成测试中.
   错误路径由 Rust 测试断言 `ErrorKind`, 不比较错误编号.
   用例写法见 `crates/ksl-runtime/tests/scripts/README.md`.
5. 注释与文档全中文, 遵循 `docs/中文科技文档协作规范.md`, 术语以 `docs/glossary.md` 为准.
6. Git 采用小步提交, 提交信息遵循 Conventional Commits. 提交默认允许;
   阶段完成后再压缩为版块提交, 压缩前说明并取得确认.
   rebase, reset 等历史改写操作须先确认.
7. 不使用子代理.

## 协作

### 职责

- Agent 起草与维护文档和注释, 并做内容审校与语言审校.
- 需求确认, 方案取舍与待确认事项由项目作者决定.
- 规范未覆盖的判断不自行写入, 记录到 `docs/roadmap.md`.

### 完成定义

变更在提交前满足:

1. 无行文括号, 无全角字符, 术语已登记. 标点规则中的禁用写法示例除外. 格式由 `scripts/check-docs.sh` 检查.
2. 章节引用为显式编号或文件路径, 不使用上文, 前文, 如前所述等模糊指代.
3. 代码示例已验证可运行, 或已标注为示意代码.
4. 有 front matter 的受影响文档已刷新 `updated`.
5. 注释与行为变更同步, 无过期注释.
6. 提交信息符合 `提交与变更` 一节的要求.

### 提交与变更

1. 文档与代码同库管理, 使用相同提交流程.
2. 提交保持原子性, 一次提交只做一件事; 术语变更单独提交.
3. 提交信息遵循 Conventional Commits, 使用祈使句, 例如 `docs: 补充 ReadKey 的终端限制`.
4. 涉及行为变更的文档修改, 在提交说明中给出动机, 变更点与影响面.
5. 随功能交付的文档与功能在同一迭代内完成, 文档缺失视为功能未完成.
6. 文档允许直接修改, Git 作为历史备份, 不保留修改前内容.

### 待确认事项

1. 需要确认的事项集中记录在 `docs/roadmap.md`, 每条以 `待确认:` 开头. 提交说明只列本次涉及的条目.
2. 评审意见逐条回应, 说明采纳, 不采纳及理由, 或补充修改.
3. 文档被外部修改后, 下一次变更前先通读相关文档.

### 变更报告

1. 文档与注释的变更报告只输出三部分: 变更文件列表, 每文件一句话摘要, 待确认问题.
2. 待确认问题至多 3 条, 记入 `docs/roadmap.md`.
3. 不输出分析过程与修改理由.

## 路径

- `crates/ksl-runtime/tests/scripts`: 脚本形式的功能测试用例.
- `examples`: 可直接用 `ksl run` 运行的示例.
- `bench`: 运行时基准用例, 说明见 `bench/README.md`.
- `scripts`: 文档与 C 源文件的格式检查; 提交与推送钩子由 `scripts/install-hooks.sh` 启用,
  示例检查由 `cargo xtask check-programs` 负责.

## 工具

- `rg`: `$HOME/.cache/opencode/bin/rg`, 不在 `PATH` 中.
- Cargo registry: `$HOME/.local/sdk/cargo/registry`; 查阅依赖源码时直接在该目录查找.
