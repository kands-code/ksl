---
updated: 2026-12-12
---

# 关于 ksl

ksl 是一个个人编程语言项目, 语法采用 Wolfram Language 风格的前缀调用, 使用 Rust 实现.
仓库说明见 `README.md`, 协作者约束见 `AGENTS.md`.
语言规则与实现见 `docs/topics/`, 未实现方向, 已确定的变更与待确认事项见 `docs/roadmap.md`.

## 1. 定位

- 个人项目.
- 通用语言, 定位接近 Python 一类命令式脚本语言, 不以函数式特性为目标.
- 运行模式以脚本为主, REPL 为辅.
- 静态类型, 类型标注由用户书写, 绑定标注可省略, 全部单态;
  不引入 trait 与子类型; 联合类型由 Data 的多个变体表达.

## 2. 语言形态

- 只有前缀调用与 `@` 特殊形式; 没有中缀表达式, 优先级与结合性.
- 绑定不可变, 状态更新生成新值; 并发使用任务与 Channel.
- 迭代通过递归表达; 失败用 `Result` 与 `Option` 表示.
- 不支持元编程与 quote.
- 内置能力由内置函数与特殊形式提供.

## 3. 文档索引

### 3.1 项目

- `docs/tutorial.md`: 教程.
- `docs/roadmap.md`: 远期方向, 已确定的变更与待确认事项.
- `docs/glossary.md`: 术语表.
- `docs/中文科技文档协作规范.md`: 中文科技文档与注释的协作规范.

### 3.2 语言

- `docs/topics/language/syntax.md`: 词法与语法, 字面值形态.
- `docs/topics/language/types.md`: 类型体系与类型检查规则.
- `docs/topics/language/evaluation.md`: 求值模型, 绑定与作用域.
- `docs/topics/language/functions.md`: 函数定义, 递归规则与闭包捕获.
- `docs/topics/language/data.md`: Data 类型, 字段访问与模式匹配.
- `docs/topics/language/errors.md`: 错误目录, 错误作用域与退出.
- `docs/topics/language/modules.md`: 模块组织, 导入导出与加载.
- `docs/topics/language/concurrency.md`: 任务, Channel 与执行上下文.

### 3.3 内置能力

- `docs/topics/library/builtins.md`: 内置能力总览, 命名约定与保留名.
- `docs/topics/library/builtins-arithmetic.md`: 算术, 取整, 最值与溢出策略.
- `docs/topics/library/builtins-math.md`: 幂, 指数, 三角, 浮点判定与常量.
- `docs/topics/library/builtins-bitwise.md`: 位运算与移位.
- `docs/topics/library/builtins-convert.md`: 数值转换.
- `docs/topics/library/builtins-compare.md`: 数值比较与布尔.
- `docs/topics/library/builtins-string.md`: 字符串, 字符, 编解码与解析.
- `docs/topics/library/builtins-regex.md`: 正则表达式.
- `docs/topics/library/builtins-list.md`: 列表与配对.
- `docs/topics/library/builtins-dict-set.md`: 字典与集合.
- `docs/topics/library/builtins-option-result.md`: Option 与 Result.
- `docs/topics/library/builtins-stdio.md`: 输出, 标准输入, 终端与环境参数.
- `docs/topics/library/builtins-files.md`: 文件, 目录, 路径与文件流.
- `docs/topics/library/builtins-process.md`: 一次性本机命令执行与输出捕获.
- `docs/topics/library/builtins-time.md`: 日期时间.
- `docs/topics/library/builtins-network.md`: TCP 原语.
- `docs/topics/library/builtins-graphics-values.md`: 图形类型, 向量, 矩形, 碰撞与颜色.
- `docs/topics/library/builtins-graphics-window.md`: 窗口, 输入, 绘制, 纹理与着色器.
- `docs/topics/library/builtins-audio.md`: 设备, 声音, 音乐与原始音频流.
- `docs/topics/library/special-forms.md`: 核心, 并发与图形特殊形式.

### 3.4 实现

- `docs/topics/implementation/architecture.md`: 流水线, 类型检查与宿主生命周期.
- `docs/topics/implementation/ir.md`: CPS IR 与线性 IR.
- `docs/topics/implementation/scheduler.md`: 调度器, 线程池与网络 I/O.
- `docs/topics/implementation/runtime.md`: 运行时值表示与全局环境.
- `docs/topics/implementation/cli.md`: 命令行, 项目配置与语言服务器.
- `docs/topics/implementation/repl.md`: 交互模式, 行编辑器与 REPL 命令.
- `docs/topics/implementation/engineering.md`: 工程约定与依赖.

### 3.5 示例与工具

- `examples/README.md`: 示例列表与运行方式.
- `bench/README.md`: 基准用例与测量方法.
- `crates/ksl-runtime/tests/scripts/README.md`: 脚本测试用例写法.
- `crates/ksl-treesitter/README.md`: tree-sitter 语法与编辑器.
