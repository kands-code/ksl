//! 内置宿主资源与值的映射.
//!
//! 内置资源实现 `ksl_value::value::NativeOpaque`, 以 `Value::NativeOpaque` 表示.
//! 每种资源以本模块的包装类型区分; 值的构造与取回按资源分组,
//! 避免值类型反向依赖 I/O 服务.

use std::io::IsTerminal as _;
use std::sync::Arc;

use jiff::ZonedDateTime;
use ksl_value::value::{NativeOpaque, Value};

use crate::io::{CommandOutput, FileHandle, SocketHandle, TcpListenerHandle};
use crate::regex::{CompiledRegex, MatchRecord};

macro_rules! resource {
    ($wrapper:ident, $inner:ty, $name:literal, $ctor:ident, $getter:ident) => {
        /// 宿主资源包装; 只用于在值上区分资源类别.
        pub struct $wrapper(pub Arc<$inner>);

        impl NativeOpaque for $wrapper {
            fn type_name(&self) -> &'static str {
                $name
            }
        }

        #[doc = concat!("以 `", $name, "` 构造值.")]
        #[must_use]
        pub fn $ctor(handle: Arc<$inner>) -> Value {
            Value::native_opaque($wrapper(handle))
        }

        #[doc = concat!("取 `", $name, "` 资源.")]
        #[must_use]
        pub fn $getter(value: &Value) -> Option<&Arc<$inner>> {
            value.as_opaque::<$wrapper>().map(|wrapper| &wrapper.0)
        }
    };
}

/// 标准输入输出端点.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StdioKind {
    Stdin,
    Stdout,
    Stderr,
}

impl NativeOpaque for StdioKind {
    fn type_name(&self) -> &'static str {
        "Stdio"
    }
}

impl StdioKind {
    /// 是否为终端.
    #[must_use]
    pub fn is_terminal(self) -> bool {
        match self {
            Self::Stdin => std::io::stdin().is_terminal(),
            Self::Stdout => std::io::stdout().is_terminal(),
            Self::Stderr => std::io::stderr().is_terminal(),
        }
    }

    /// 是否可读.
    #[must_use]
    pub fn is_readable(self) -> bool {
        self == Self::Stdin
    }

    /// 是否可写.
    #[must_use]
    pub fn is_writable(self) -> bool {
        self != Self::Stdin
    }

    /// 用户可见名字.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Stdin => "Stdin",
            Self::Stdout => "Stdout",
            Self::Stderr => "Stderr",
        }
    }
}

/// 以 `Stdio` 构造值.
#[must_use]
pub fn stdio(kind: StdioKind) -> Value {
    Value::native_opaque(kind)
}

/// 取 `Stdio` 端点.
#[must_use]
pub fn as_stdio(value: &Value) -> Option<StdioKind> {
    value.as_opaque::<StdioKind>().copied()
}

resource!(FileResource, FileHandle, "File", file, as_file);
resource!(
    CommandOutputResource,
    CommandOutput,
    "CommandOutput",
    command_output,
    as_command_output
);
resource!(SocketResource, SocketHandle, "Socket", socket, as_socket);
resource!(
    TcpListenerResource,
    TcpListenerHandle,
    "TcpListener",
    tcp_listener,
    as_tcp_listener
);
resource!(
    DateTimeResource,
    ZonedDateTime,
    "DateTime",
    date_time,
    as_date_time
);
resource!(RegexResource, CompiledRegex, "Regex", regex, as_regex);
resource!(
    RegexMatchResource,
    MatchRecord,
    "RegexMatch",
    regex_match,
    as_regex_match
);
