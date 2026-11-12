//! ksl 宿主: 把源码加载, 检查与执行串成一条路径.
//!
//! 批处理与交互共用同一套状态; 模块执行也在本层.
//! 命令行负责参数解析, 诊断渲染与 REPL/LSP 界面.

mod host;
mod module;

pub use host::{Host, InputOutcome, RunOutcome};
