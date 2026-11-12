//! 内置 Data 类型表.
//!
//! 类型名与变体顺序是语言的一部分; 前端据此建立 Data 表, 保留名与签名共用同一份定义.

use std::sync::LazyLock;

use ksl_base::name::Name;
use ksl_base::types::Type;

use crate::capability::{Capabilities, Capability};

/// 一个内置 Data 类型.
pub struct BuiltinData {
    pub name: &'static str,
    pub variants: Vec<BuiltinVariant>,
    /// 所属可选能力; `None` 表示语言核心.
    pub capability: Option<Capability>,
}

impl BuiltinData {
    /// 当前能力集合下是否可见.
    #[must_use]
    pub fn enabled(&self, capabilities: Capabilities) -> bool {
        self.capability
            .is_none_or(|capability| capabilities.has(capability))
    }
}

/// 一个内置变体.
pub struct BuiltinVariant {
    pub name: &'static str,
    pub fields: Vec<Type>,
}

/// 由变体表构造内置 Data 类型; 项顺序即变体顺序.
macro_rules! data_info {
    ($($name:literal => [$($field:expr),*]),* $(,)?) => {
        vec![$(BuiltinVariant { name: $name, fields: vec![$($field),*] }),*]
    };
}

/// 全部内置 Data 类型.
#[must_use]
pub fn builtin_data_types() -> &'static [BuiltinData] {
    static TYPES: LazyLock<Vec<BuiltinData>> = LazyLock::new(|| {
        vec![
            core("ExitReason", exit_reason()),
            core("ChannelError", channel_error()),
            core("FileError", file_error()),
            core("StdioError", stdio_error()),
            core("NumberParseError", number_parse_error()),
            core("Utf8Error", utf8_error()),
            core("SocketError", socket_error()),
            core("TimeError", time_error()),
            core("KeyEvent", key_event()),
            core("RegexError", regex_error()),
            core("CommandInput", command_input()),
            core("CommandOption", command_option()),
            core("CommandStatus", command_status()),
            core("CommandError", command_error()),
            graphics("Vector2", vector2()),
            graphics("Rectangle", rectangle()),
            graphics("Color", color()),
            graphics("Key", crate::graphics::key_variants()),
            graphics("MouseButton", crate::graphics::mouse_button_variants()),
            graphics("MouseCursor", crate::graphics::mouse_cursor_variants()),
            graphics("WindowOption", crate::graphics::window_option_variants()),
            graphics("TextureFilter", crate::graphics::texture_filter_variants()),
            graphics("TextureWrap", crate::graphics::texture_wrap_variants()),
            graphics("ShaderValue", crate::graphics::shader_value_variants()),
            graphics("GraphicsError", crate::graphics::graphics_error_variants()),
            audio("AudioError", crate::audio::audio_error_variants()),
        ]
    });
    TYPES.as_slice()
}

/// 语言核心的 Data 类型.
fn core(name: &'static str, variants: Vec<BuiltinVariant>) -> BuiltinData {
    BuiltinData {
        name,
        variants,
        capability: None,
    }
}

/// 图形能力的 Data 类型.
fn graphics(name: &'static str, variants: Vec<BuiltinVariant>) -> BuiltinData {
    BuiltinData {
        name,
        variants,
        capability: Some(Capability::Graphics),
    }
}

/// 音频能力的 Data 类型.
fn audio(name: &'static str, variants: Vec<BuiltinVariant>) -> BuiltinData {
    BuiltinData {
        name,
        variants,
        capability: Some(Capability::Audio),
    }
}

fn exit_reason() -> Vec<BuiltinVariant> {
    data_info! {
        "Cancelled" => [],
        "Failed" => [Type::Str],
    }
}

fn channel_error() -> Vec<BuiltinVariant> {
    data_info! {
        "Closed" => [],
    }
}

fn stdio_error() -> Vec<BuiltinVariant> {
    data_info! {
        "NotReadable" => [],
        "NotWritable" => [],
        "NotATerminal" => [],
        "RawModeRequired" => [],
        "RawModeHeld" => [],
        "RawModeActive" => [],
        "BrokenPipe" => [],
        "Unavailable" => [],
        "Other" => [Type::Str],
    }
}

fn file_error() -> Vec<BuiltinVariant> {
    data_info! {
        "NotFound" => [Type::Str],
        "PermissionDenied" => [Type::Str],
        "AlreadyExists" => [Type::Str],
        "InvalidUtf8" => [Type::Str],
        "NotADirectory" => [Type::Str],
        "IsADirectory" => [Type::Str],
        "DirectoryNotEmpty" => [Type::Str],
        // 句柄已关闭或无效; 无路径可报, 故不带载荷.
        "InvalidHandle" => [],
        // 句柄方向不符; 无路径或消息可报.
        "NotReadable" => [],
        "NotWritable" => [],
        "Other" => [Type::Str],
    }
}

fn number_parse_error() -> Vec<BuiltinVariant> {
    data_info! {
        "Empty" => [],
        "Invalid" => [],
        "OutOfRange" => [],
    }
}

fn utf8_error() -> Vec<BuiltinVariant> {
    data_info! {
        "Invalid" => [Type::U64],
        "Incomplete" => [Type::U64],
    }
}

fn socket_error() -> Vec<BuiltinVariant> {
    data_info! {
        "TimedOut" => [],
        "ConnectionRefused" => [],
        "ConnectionReset" => [],
        "ConnectionClosed" => [],
        "Closed" => [],
        "AddrInUse" => [],
        "AddrNotAvailable" => [],
        "PermissionDenied" => [],
        "InvalidUtf8" => [],
        "LineTooLong" => [],
        "TooLarge" => [],
        "UnexpectedEof" => [],
        "InvalidArgument" => [Type::Str],
        "Other" => [Type::Str],
    }
}

fn time_error() -> Vec<BuiltinVariant> {
    data_info! {
        "InvalidFormat" => [Type::Str],
        "UnknownZone" => [Type::Str],
        "InvalidField" => [Type::Str],
    }
}

fn key_event() -> Vec<BuiltinVariant> {
    data_info! {
        // 修饰键折进变体, F 键带编号.
        "Char" => [Type::Char],
        "Ctrl" => [Type::Char],
        "Alt" => [Type::Char],
        "F" => [Type::U8],
        "Enter" => [],
        "Escape" => [],
        "Backspace" => [],
        "Tab" => [],
        "BackTab" => [],
        "Up" => [],
        "Down" => [],
        "Left" => [],
        "Right" => [],
        "Home" => [],
        "End" => [],
        "PageUp" => [],
        "PageDown" => [],
        "Delete" => [],
        "Insert" => [],
    }
}

fn regex_error() -> Vec<BuiltinVariant> {
    data_info! {
        "Invalid" => [Type::U64],
        "UnclosedGroup" => [Type::U64],
        "UnopenedGroup" => [Type::U64],
        "UnclosedClass" => [Type::U64],
        "InvalidClass" => [Type::U64],
        "InvalidEscape" => [Type::U64],
        "InvalidNumber" => [Type::U64],
        "InvalidRepeat" => [Type::U64],
        "InvalidName" => [Type::U64],
        "DuplicateName" => [Type::U64],
        "InvalidFlag" => [Type::U64],
        "InvalidUnicode" => [Type::U64],
        "UnsupportedFeature" => [Type::U64],
        "TooComplex" => [Type::U64],
        // 编译体积超限针对整个模式, 没有位置可报.
        "TooLarge" => [],
    }
}

fn command_input() -> Vec<BuiltinVariant> {
    data_info! {
        "Text" => [Type::Str],
        "Binary" => [Type::list(Type::U8)],
    }
}

fn command_option() -> Vec<BuiltinVariant> {
    data_info! {
        "Cwd" => [Type::Str],
        "Env" => [Type::list(Type::pair(Type::Str, Type::Str))],
        "Input" => [Type::data(Name::new("CommandInput"))],
    }
}

fn command_status() -> Vec<BuiltinVariant> {
    data_info! {
        "Exit" => [Type::U64],
        "Signal" => [Type::U64],
    }
}

fn command_error() -> Vec<BuiltinVariant> {
    data_info! {
        "NotFound" => [Type::Str],
        "PermissionDenied" => [Type::Str],
        "InvalidCwd" => [Type::Str],
        "DuplicateOption" => [Type::Str],
        "DuplicateEnv" => [Type::Str],
        "OutputTooLarge" => [Type::Str],
        "Other" => [Type::Str],
    }
}

fn vector2() -> Vec<BuiltinVariant> {
    data_info! {
        "Vec2" => [Type::F32, Type::F32],
    }
}

fn rectangle() -> Vec<BuiltinVariant> {
    data_info! {
        "Rect" => [Type::F32, Type::F32, Type::F32, Type::F32],
    }
}

fn color() -> Vec<BuiltinVariant> {
    data_info! {
        "Rgba" => [Type::U8, Type::U8, Type::U8, Type::U8],
    }
}
