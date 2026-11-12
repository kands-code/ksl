//! 标准输出与显式 Stdio 内置函数.

use ksl_base::name::{Name, keywords};
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::{Value, data_value0, result_err, result_ok};

use super::Machine;

impl Machine {
    /// 写出标准输出或标准错误.
    pub(super) fn print_builtin(&self, error: bool, args: &[Value]) -> Result<Value, Error> {
        let Some(Value::Str(text)) = args.first() else {
            return Err(Error::internal("Print 的实参形态不符"));
        };
        let Some(io) = &self.io else {
            return Err(Error::internal("Print 缺少输出服务"));
        };
        if error {
            io.print_error(text)?;
        } else {
            io.print(text)?;
        }
        Ok(Value::Nil)
    }

    /// 向显式 Stdio 句柄写入文本.
    pub(super) fn write_stdio_builtin(
        &self,
        line: bool,
        args: &[Value],
    ) -> Result<Value, Error> {
        let Some(io) = &self.io else {
            return Err(Error::internal("WriteStdio 缺少输出服务"));
        };
        let Some(kind) = args.first().and_then(ksl_io::host::as_stdio) else {
            return Err(Error::internal("WriteStdio 的实参不是 Stdio"));
        };
        if !kind.is_writable() {
            return Ok(result_err(stdio_error("NotWritable")));
        }
        let Some(Value::Str(text)) = args.get(1) else {
            return Err(Error::internal("WriteStdio 的文本不是 string"));
        };
        let text = if line {
            format!("{text}\n")
        } else {
            text.to_string()
        };
        let result = if kind == ksl_io::host::StdioKind::Stderr {
            io.print_error(&text)
        } else {
            io.print(&text)
        }
        .and_then(|()| io.flush_output());
        Ok(match result {
            Ok(()) => result_ok(Value::Nil),
            Err(error) => result_err(stdio_error_from(&error)),
        })
    }

    /// 向显式 Stdio 句柄写入原始字节.
    pub(super) fn write_bytes_stdio_builtin(&self, args: &[Value]) -> Result<Value, Error> {
        let Some(io) = &self.io else {
            return Err(Error::internal("WriteBytesStdio 缺少输出服务"));
        };
        let Some(kind) = args.first().and_then(ksl_io::host::as_stdio) else {
            return Err(Error::internal("WriteBytesStdio 的实参不是 Stdio"));
        };
        if !kind.is_writable() {
            return Ok(result_err(stdio_error("NotWritable")));
        }
        let bytes = ksl_value::args::bytes_arg(args, 1, "WriteBytesToStdio 的内容")?;
        let result = io
            .print_bytes(kind == ksl_io::host::StdioKind::Stderr, &bytes)
            .and_then(|()| io.flush_output());
        Ok(match result {
            Ok(()) => result_ok(Value::Nil),
            Err(error) => result_err(stdio_error_from(&error)),
        })
    }

    /// 冲刷显式 Stdio 句柄.
    pub(super) fn flush_stdio_builtin(&self, args: &[Value]) -> Result<Value, Error> {
        let Some(kind) = args.first().and_then(ksl_io::host::as_stdio) else {
            return Err(Error::internal("FlushStdio 的实参不是 Stdio"));
        };
        if !kind.is_writable() {
            return Ok(result_ok(Value::Nil));
        }
        let Some(io) = &self.io else {
            return Err(Error::internal("FlushStdio 缺少输出服务"));
        };
        Ok(match io.flush_output() {
            Ok(()) => result_ok(Value::Nil),
            Err(error) => result_err(stdio_error_from(&error)),
        })
    }
}

fn stdio_error(variant: &str) -> Value {
    data_value0(keywords().stdio_error_.clone(), Name::new(variant))
}

fn stdio_error_from(error: &Error) -> Value {
    match error {
        Error::BrokenPipe => stdio_error("BrokenPipe"),
        Error::Exit(_) => ksl_value::value::data_value(
            keywords().stdio_error_.clone(),
            Name::new("Other"),
            [Value::string("Exit")],
        ),
        Error::Runtime(error) => ksl_value::value::data_value(
            keywords().stdio_error_.clone(),
            Name::new("Other"),
            [Value::string(&error.title())],
        ),
    }
}
