//! 保留名: 内置函数, 特殊形式, 字面关键字与内置类型名.
//!
//! 这些名字在值位置与类型位置都不允许用户覆盖.
//! 同一名字在全语言只有一种含义.
//! 中文及其他 Unicode 标识符不与保留名冲突.

use std::collections::HashSet;
use std::sync::LazyLock;

use ksl_base::name::{Name, keywords};

use crate::capability::Capabilities;

/// 内置不透明类型名; 导出签名检查与保留名共用这一份定义.
pub const BUILTIN_OPAQUE_TYPE_NAMES: &[&str] = &[
    "File",
    "Stdio",
    "CommandOutput",
    "DateTime",
    "Socket",
    "TcpListener",
    "Regex",
    "RegexMatch",
];

/// 原始类型名; 不可再分解的基础值类型.
pub const PRIMITIVE_TYPE_NAMES: &[&str] = &[
    "i64", "i32", "u8", "u32", "u64", "f32", "f64", "char", "bool", "string", "nil",
];

/// 内置参数化类型构造器名.
pub const TYPE_CONSTRUCTOR_NAMES: &[&str] = &[
    "List",
    "Dict",
    "Set",
    "Pair",
    "Option",
    "Result",
    "Task",
    "Sender",
    "Receiver",
];

/// 语言内置类型名; 不含内置 Data 与不透明类型名.
static BASE_TYPE_NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    PRIMITIVE_TYPE_NAMES
        .iter()
        .chain(TYPE_CONSTRUCTOR_NAMES)
        .copied()
        .collect()
});

/// 内置 Data 类型名; 由内置 Data 表派生.
pub static BUILTIN_DATA_TYPE_NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    crate::data::builtin_data_types()
        .iter()
        .map(|data| data.name)
        .collect()
});

/// 内置类型名; 保留名, 编辑器名单与生成脚本共用这一份定义.
pub static BUILTIN_TYPE_NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let mut names = BASE_TYPE_NAMES.to_vec();
    names.extend(BUILTIN_DATA_TYPE_NAMES.iter().copied());
    names.extend(BUILTIN_OPAQUE_TYPE_NAMES.iter().copied());
    names.extend(crate::graphics::OPAQUE_TYPE_NAMES.iter().copied());
    names.extend(crate::audio::OPAQUE_TYPE_NAMES.iter().copied());
    names
});

/// 当前能力集合可用的内置 Data 类型名.
pub fn builtin_data_type_names_enabled(
    capabilities: Capabilities,
) -> impl Iterator<Item = &'static str> {
    crate::data::builtin_data_types()
        .iter()
        .filter(move |data| data.enabled(capabilities))
        .map(|data| data.name)
}

/// 当前能力集合可用的内置不透明类型名.
pub fn builtin_opaque_type_names_enabled(
    capabilities: Capabilities,
) -> impl Iterator<Item = &'static str> {
    BUILTIN_OPAQUE_TYPE_NAMES
        .iter()
        .copied()
        .chain(
            crate::graphics::OPAQUE_TYPE_NAMES
                .iter()
                .copied()
                .filter(move |_| capabilities.has_graphics()),
        )
        .chain(
            crate::audio::OPAQUE_TYPE_NAMES
                .iter()
                .copied()
                .filter(move |_| capabilities.has_audio()),
        )
}

/// 名字是否为当前能力集合的保留名.
pub fn is_reserved(name: &Name, capabilities: Capabilities) -> bool {
    if let Some(kind) = crate::forms::FormKind::from_name(name.as_str()) {
        return kind
            .capability()
            .is_none_or(|capability| capabilities.has(capability));
    }
    if crate::builtin::available_id(name, capabilities).is_some() {
        return true;
    }
    if let Some(data) = crate::data::builtin_data_types()
        .iter()
        .find(|data| data.name == name.as_str())
    {
        return data.enabled(capabilities);
    }
    if crate::graphics::OPAQUE_TYPE_NAMES.contains(&name.as_str()) {
        return capabilities.has_graphics();
    }
    if crate::audio::OPAQUE_TYPE_NAMES.contains(&name.as_str()) {
        return capabilities.has_audio();
    }
    NAMES.contains(name)
}

/// 除内置函数外的保留名文本; 内置函数名由内置注册表单独提供.
pub fn names() -> impl Iterator<Item = String> {
    NAMES.iter().map(|name| name.as_str().to_string())
}

/// 内置函数之外的保留名集合.
static NAMES: LazyLock<HashSet<Name>> = LazyLock::new(|| {
    let kw = keywords();
    let mut names: HashSet<Name> = [kw.true_.clone(), kw.false_.clone(), kw.nil_.clone()]
        .into_iter()
        .chain(crate::forms::special_form_names().map(Name::new))
        .collect();
    for text in BUILTIN_TYPE_NAMES.iter() {
        names.insert(Name::new(text));
    }
    names.extend(crate::ops::operation_names().map(Name::new));
    names
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_type_keywords_match_catalog() {
        let kw = keywords();
        let types = [
            ("Fn", &kw.fn_),
            ("i64", &kw.i64_),
            ("i32", &kw.i32_),
            ("u8", &kw.u8_),
            ("u32", &kw.u32_),
            ("u64", &kw.u64_),
            ("f32", &kw.f32_),
            ("f64", &kw.f64_),
            ("char", &kw.char_),
            ("bool", &kw.bool_),
            ("string", &kw.string_),
            ("List", &kw.list_),
            ("Dict", &kw.dict_),
            ("Set", &kw.set_),
            ("Pair", &kw.pair_),
            ("Option", &kw.option_),
            ("Result", &kw.result_),
            ("Task", &kw.task_),
            ("Sender", &kw.sender_),
            ("Receiver", &kw.receiver_),
            ("Stdio", &kw.stdio_),
            ("ChannelError", &kw.channel_error_),
            ("StdioError", &kw.stdio_error_),
            ("File", &kw.file_),
            ("CommandOutput", &kw.command_output_),
            ("DateTime", &kw.date_time_),
            ("Socket", &kw.socket_),
            ("TcpListener", &kw.tcp_listener_),
            ("Regex", &kw.regex_),
            ("RegexMatch", &kw.regex_match_),
            ("ExitReason", &kw.exit_reason_),
        ];
        for (expected, name) in types {
            assert_eq!(name.as_str(), expected);
            assert!(is_reserved(name, Capabilities::all()), "{expected} 应为保留名");
        }

        for (expected, name) in [("true", &kw.true_), ("false", &kw.false_), ("nil", &kw.nil_)]
        {
            assert_eq!(name.as_str(), expected);
            assert!(is_reserved(name, Capabilities::all()), "{expected} 应为保留名");
        }
    }
}
