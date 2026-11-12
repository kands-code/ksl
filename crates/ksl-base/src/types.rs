//! 类型表示.
//!
//! 显示形态与 `docs/topics/language/types.md` 的记号一致, 用于错误消息.

use std::fmt;
use std::sync::Arc;

use crate::name::Name;

/// 定义一套类型形态; `Type` 与 `InferTy` 共用, 仅推断期额外带 `Var`.
///
/// 宏展开处需要 `Arc` 与 `Name` 在作用域内.
#[macro_export]
macro_rules! type_shape {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident { $($extra:tt)* }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        $vis enum $name {
            I64,
            I32,
            U8,
            U32,
            U64,
            F32,
            F64,
            Char,
            Bool,
            Str,
            Nil,
            Never,
            Fn(Arc<[$name]>, Arc<$name>),
            List(Arc<$name>),
            Dict(Arc<$name>, Arc<$name>),
            Set(Arc<$name>),
            Pair(Arc<$name>, Arc<$name>),
            Option(Arc<$name>),
            Result(Arc<$name>, Arc<$name>),
            Task(Arc<$name>),
            Sender(Arc<$name>),
            Receiver(Arc<$name>),
            Data(Name),
            Opaque(Name),
            $($extra)*
        }
    };
}

type_shape! {
    /// 类型系统的全部形态.
    pub enum Type {}
}

impl Type {
    /// 构造函数类型.
    #[must_use]
    pub fn function(params: Vec<Self>, ret: Self) -> Self {
        Self::Fn(params.into(), Arc::new(ret))
    }

    /// 构造具名 Data 类型.
    #[must_use]
    pub fn data(name: Name) -> Self {
        Self::Data(name)
    }

    /// 构造具名不透明类型.
    #[must_use]
    pub fn opaque(name: Name) -> Self {
        Self::Opaque(name)
    }

    /// 内置不透明类型 `File`.
    #[must_use]
    pub fn file() -> Self {
        Self::opaque(crate::name::keywords().file_.clone())
    }

    /// 内置不透明类型 `CommandOutput`.
    #[must_use]
    pub fn command_output() -> Self {
        Self::opaque(crate::name::keywords().command_output_.clone())
    }

    /// 内置不透明类型 `DateTime`.
    #[must_use]
    pub fn date_time() -> Self {
        Self::opaque(crate::name::keywords().date_time_.clone())
    }

    /// 内置不透明类型 `Socket`.
    #[must_use]
    pub fn socket() -> Self {
        Self::opaque(crate::name::keywords().socket_.clone())
    }

    /// 内置不透明类型 `TcpListener`.
    #[must_use]
    pub fn tcp_listener() -> Self {
        Self::opaque(crate::name::keywords().tcp_listener_.clone())
    }

    /// 内置不透明类型 `Regex`.
    #[must_use]
    pub fn regex() -> Self {
        Self::opaque(crate::name::keywords().regex_.clone())
    }

    /// 内置不透明类型 `RegexMatch`.
    #[must_use]
    pub fn regex_match() -> Self {
        Self::opaque(crate::name::keywords().regex_match_.clone())
    }

    /// 构造 `List[T]`.
    #[must_use]
    pub fn list(inner: Self) -> Self {
        Self::List(Arc::new(inner))
    }

    /// 构造 `Dict[K, V]`.
    #[must_use]
    pub fn dict(key: Self, value: Self) -> Self {
        Self::Dict(Arc::new(key), Arc::new(value))
    }

    /// 构造 `Set[T]`.
    #[must_use]
    pub fn set(inner: Self) -> Self {
        Self::Set(Arc::new(inner))
    }

    /// 构造 `Pair[A, B]`.
    #[must_use]
    pub fn pair(first: Self, second: Self) -> Self {
        Self::Pair(Arc::new(first), Arc::new(second))
    }

    /// 构造 `Option[T]`.
    #[must_use]
    pub fn option(inner: Self) -> Self {
        Self::Option(Arc::new(inner))
    }

    /// 构造 `Result[T, E]`.
    #[must_use]
    pub fn result(ok: Self, err: Self) -> Self {
        Self::Result(Arc::new(ok), Arc::new(err))
    }

    /// 构造 `Task[R]`.
    #[must_use]
    pub fn task(ret: Self) -> Self {
        Self::Task(Arc::new(ret))
    }

    /// 构造 `Sender[T]`.
    #[must_use]
    pub fn sender(inner: Self) -> Self {
        Self::Sender(Arc::new(inner))
    }

    /// 构造 `Receiver[T]`.
    #[must_use]
    pub fn receiver(inner: Self) -> Self {
        Self::Receiver(Arc::new(inner))
    }

    /// 内置不透明类型 `Stdio`.
    #[must_use]
    pub fn stdio() -> Self {
        Self::opaque(crate::name::keywords().stdio_.clone())
    }

    /// 是否为不可再分解的基础值类型.
    #[must_use]
    pub fn is_primitive(&self) -> bool {
        matches!(
            self,
            Self::I64
                | Self::I32
                | Self::U8
                | Self::U32
                | Self::U64
                | Self::F32
                | Self::F64
                | Self::Char
                | Self::Bool
                | Self::Str
                | Self::Nil
        )
    }

    /// 是否为整数类型.
    #[must_use]
    pub fn is_integer(&self) -> bool {
        matches!(self, Self::I64 | Self::I32 | Self::U8 | Self::U32 | Self::U64)
    }

    /// 是否为浮点类型.
    #[must_use]
    pub fn is_float(&self) -> bool {
        matches!(self, Self::F32 | Self::F64)
    }

    /// 是否为文本类型.
    #[must_use]
    pub fn is_text(&self) -> bool {
        matches!(self, Self::Str | Self::Char)
    }

    /// 取出无参数 Data 类型的名字.
    #[must_use]
    pub fn as_data(&self) -> Option<&Name> {
        match self {
            Self::Data(name) => Some(name),
            _ => None,
        }
    }

    /// 取出类型构造器的参数; Data 视为零参数构造器, 标量与函数返回 None.
    #[must_use]
    pub fn type_args(&self) -> Option<Vec<&Self>> {
        match self {
            Self::List(inner) | Self::Set(inner) | Self::Option(inner) => Some(vec![inner]),
            Self::Dict(key, value) | Self::Pair(key, value) | Self::Result(key, value) => {
                Some(vec![key, value])
            },
            Self::Task(inner) | Self::Sender(inner) | Self::Receiver(inner) => {
                Some(vec![inner])
            },
            Self::Data(_) => Some(Vec::new()),
            _ => None,
        }
    }

    /// 若为 `List[T]`, 返回元素类型.
    #[must_use]
    pub fn as_list(&self) -> Option<&Self> {
        match self {
            Self::List(inner) => Some(inner),
            _ => None,
        }
    }

    /// 若为 `Dict[K, V]`, 返回键类型与值类型.
    #[must_use]
    pub fn as_dict(&self) -> Option<(&Self, &Self)> {
        match self {
            Self::Dict(key, value) => Some((key, value)),
            _ => None,
        }
    }

    /// 若为 `Set[T]`, 返回元素类型.
    #[must_use]
    pub fn as_set(&self) -> Option<&Self> {
        match self {
            Self::Set(inner) => Some(inner),
            _ => None,
        }
    }

    /// 若为 `Pair[A, B]`, 返回两个分量类型.
    #[must_use]
    pub fn as_pair(&self) -> Option<(&Self, &Self)> {
        match self {
            Self::Pair(first, second) => Some((first, second)),
            _ => None,
        }
    }

    /// 若为 `Option[T]`, 返回元素类型.
    #[must_use]
    pub fn as_option(&self) -> Option<&Self> {
        match self {
            Self::Option(inner) => Some(inner),
            _ => None,
        }
    }

    /// 若为 `Result[T, E]`, 返回成功类型与错误类型.
    #[must_use]
    pub fn as_result(&self) -> Option<(&Self, &Self)> {
        match self {
            Self::Result(ok, err) => Some((ok, err)),
            _ => None,
        }
    }

    /// 若为 `Task[R]`, 返回返回类型.
    #[must_use]
    pub fn as_task(&self) -> Option<&Self> {
        match self {
            Self::Task(inner) => Some(inner),
            _ => None,
        }
    }

    /// 若为 `Sender[T]`, 返回消息类型.
    #[must_use]
    pub fn as_sender(&self) -> Option<&Self> {
        match self {
            Self::Sender(inner) => Some(inner),
            _ => None,
        }
    }

    /// 若为 `Receiver[T]`, 返回消息类型.
    #[must_use]
    pub fn as_receiver(&self) -> Option<&Self> {
        match self {
            Self::Receiver(inner) => Some(inner),
            _ => None,
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", crate::display::TypeFormatter::new(self, None))
    }
}
