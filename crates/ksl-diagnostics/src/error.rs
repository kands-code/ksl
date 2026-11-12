//! 错误目录: 全部用户可见错误的唯一来源.
//!
//! 词法, 语法, 模块, 类型检查, 运行时五类的错误归入同一枚举.
//! 每种错误有所属阶段与规范标题; 阶段分为 `lex`, `parse`, `module`, `check` 与 `runtime`.
//! 阶段由过程宏按标注生成, 种类名取枚举变体名.
//! 阶段只用于报告与编辑器分组, 具体种类不是稳定契约.
//!
//! 内部错误属实现缺陷, 不入目录, 没有阶段, 单独渲染.
//! 种类可携带数据, 如期望与实得的类型, 实参个数; 措辞由种类生成.

mod kind;
mod ksl;
mod render;
mod runtime;

pub use kind::{ErrorKind, ErrorPhase};
pub use ksl::KslError;
pub use ksl_base::fail::FailKind;
pub use runtime::RuntimeError;

#[cfg(test)]
mod tests;
