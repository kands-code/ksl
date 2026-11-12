//! 路径, 环境变量, 关闭态文件句柄与逻辑内置函数.

use std::path::Path;

use arcstr::ArcStr;
use ksl_base::source::Span;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::args::{bool_arg, str_arg};
use ksl_value::value::{Value, option_none, option_some};

pub(crate) fn join_path(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let base = str_arg(a, 0, "JoinPath 的基准路径")?;
    let child = str_arg(a, 1, "JoinPath 的子路径")?;
    let joined = Path::new(base).join(child);
    Ok(Value::Str(ArcStr::from(joined.to_string_lossy().as_ref())))
}

/// 空文件句柄: 处于关闭态, 任何读写都报 `FileError/InvalidHandle`.
// 常量函数与内置函数签名一致, 统一返回 Result.
#[expect(clippy::unnecessary_wraps)]
pub(crate) fn closed_file(_: &[Value], _: Option<Span>) -> Result<Value, Error> {
    Ok(ksl_io::io::closed_file())
}

pub(crate) fn path_file_name(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let path = str_arg(a, 0, "PathFileName 的路径")?;
    Ok(Path::new(path).file_name().map_or_else(option_none, |name| {
        option_some(Value::Str(ArcStr::from(name.to_string_lossy().as_ref())))
    }))
}

pub(crate) fn path_parent(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let path = str_arg(a, 0, "PathParent 的路径")?;
    Ok(Path::new(path).parent().map_or_else(option_none, |parent| {
        option_some(Value::Str(ArcStr::from(parent.to_string_lossy().as_ref())))
    }))
}

pub(crate) fn path_extension(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let path = str_arg(a, 0, "PathExtension 的路径")?;
    Ok(Path::new(path)
        .extension()
        .map_or_else(option_none, |extension| {
            option_some(Value::Str(ArcStr::from(extension.to_string_lossy().as_ref())))
        }))
}

pub(crate) fn path_stem(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let path = str_arg(a, 0, "PathStem 的路径")?;
    Ok(Path::new(path).file_stem().map_or_else(option_none, |stem| {
        option_some(Value::Str(ArcStr::from(stem.to_string_lossy().as_ref())))
    }))
}

pub(crate) fn is_path_absolute(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let path = str_arg(a, 0, "IsPathAbsolute 的路径")?;
    Ok(Value::Bool(Path::new(path).is_absolute()))
}

pub(crate) fn get_env(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let name = str_arg(a, 0, "GetEnv 的实参")?;
    match std::env::var(name) {
        Ok(value) => Ok(option_some(Value::Str(ArcStr::from(value)))),
        Err(_) => Ok(option_none()),
    }
}

#[expect(clippy::unnecessary_wraps)]
pub(crate) fn stdin(_: &[Value], _: Option<Span>) -> Result<Value, Error> {
    Ok(ksl_io::host::stdio(ksl_io::host::StdioKind::Stdin))
}

#[expect(clippy::unnecessary_wraps)]
pub(crate) fn stdout(_: &[Value], _: Option<Span>) -> Result<Value, Error> {
    Ok(ksl_io::host::stdio(ksl_io::host::StdioKind::Stdout))
}

#[expect(clippy::unnecessary_wraps)]
pub(crate) fn stderr(_: &[Value], _: Option<Span>) -> Result<Value, Error> {
    Ok(ksl_io::host::stdio(ksl_io::host::StdioKind::Stderr))
}

pub(crate) fn is_terminal(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let Some(kind) = a.first().and_then(ksl_io::host::as_stdio) else {
        return Err(Error::internal("IsTerminal 的实参不是 Stdio"));
    };
    Ok(Value::Bool(kind.is_terminal()))
}

pub(crate) fn bool1(a: &[Value]) -> Result<bool, Error> {
    bool_arg(a, 0, "bool 函数的实参")
}
pub(crate) fn bool2(a: &[Value]) -> Result<(bool, bool), Error> {
    Ok((
        bool_arg(a, 0, "bool 函数的实参")?,
        bool_arg(a, 1, "bool 函数的实参")?,
    ))
}

pub(crate) fn not(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    Ok(Value::Bool(!bool1(a)?))
}
pub(crate) fn and(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = bool2(a)?;
    Ok(Value::Bool(x && y))
}
pub(crate) fn or(a: &[Value], _: Option<Span>) -> Result<Value, Error> {
    let (x, y) = bool2(a)?;
    Ok(Value::Bool(x || y))
}
