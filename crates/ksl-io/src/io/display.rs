//! 标准流写出.
//!
//! 程序输出直接写到标准输出或标准错误; 终端行编辑只属于 REPL 会话.
//! 写出统一经 `Stdio` 串行化, 每次写出后立即冲刷.

use std::sync::Arc;

use ksl_diagnostics::error::RuntimeError as Error;

use super::output_error;
use super::stdio::Stdio;
use crate::terminal::TerminalHandle;
use crate::terminal::state::TerminalFlags;

/// 一次运行时的终端共享状态.
pub(super) struct TerminalShared {
    stdio: Stdio,
    flags: Arc<TerminalFlags>,
    terminal: TerminalHandle,
}

impl TerminalShared {
    #[must_use]
    pub(super) fn new() -> Self {
        Self {
            stdio: Stdio::new(),
            flags: Arc::new(TerminalFlags::new()),
            terminal: TerminalHandle::new(),
        }
    }

    #[must_use]
    pub(super) fn stdio(&self) -> &Stdio {
        &self.stdio
    }

    #[must_use]
    pub(super) fn flags(&self) -> &TerminalFlags {
        &self.flags
    }

    #[must_use]
    pub(super) fn flags_handle(&self) -> Arc<TerminalFlags> {
        Arc::clone(&self.flags)
    }

    #[must_use]
    pub(super) fn terminal(&self) -> &TerminalHandle {
        &self.terminal
    }
}

/// 写出标准输出.
pub(super) fn print(shared: &TerminalShared, text: &str) -> Result<(), Error> {
    shared
        .stdio()
        .write_stdout(text)
        .map_err(|error| output_error(&error, "写出标准输出"))
}

/// 写出标准错误.
pub(super) fn print_error(shared: &TerminalShared, text: &str) -> Result<(), Error> {
    shared
        .stdio()
        .write_stderr(text)
        .map_err(|error| output_error(&error, "写出标准错误"))
}

/// 写出标准输出原始字节.
pub(super) fn print_bytes(shared: &TerminalShared, bytes: &[u8]) -> Result<(), Error> {
    shared
        .stdio()
        .write_stdout_bytes(bytes)
        .map_err(|error| output_error(&error, "写出标准输出"))
}

/// 写出标准错误原始字节.
pub(super) fn print_error_bytes(shared: &TerminalShared, bytes: &[u8]) -> Result<(), Error> {
    shared
        .stdio()
        .write_stderr_bytes(bytes)
        .map_err(|error| output_error(&error, "写出标准错误"))
}
