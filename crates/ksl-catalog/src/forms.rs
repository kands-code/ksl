//! 特殊形式的种类与名称.
//!
//! 名称表是特殊形式名的唯一来源: 解析层按名查种类并分派,
//! 保留名与编辑器名单按表取名.

use crate::capability::Capability;

/// 由一份形式清单生成种类, 名字查询与名单.
macro_rules! define_forms {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident => $text:literal
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )*
        }

        impl $name {
            /// 按名查种类; 名字不是特殊形式时返回 `None`.
            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $(
                        $text => Some(Self::$variant),
                    )*
                    _ => None,
                }
            }
        }

        const SPECIAL_FORM_NAMES: &[&str] = &[$($text),*];
    };
}

define_forms! {
    /// 特殊形式的种类.
    ///
    /// 种类只区分形式本身, 不含操作数与结果类型.
    pub enum FormKind {
        Let => "Let",
        Block => "Block",
        If => "If",
        Which => "Which",
        Fn => "Fn",
        Def => "Def",
        Exit => "Exit",
        Main => "Main",
        Spawn => "Spawn",
        Detach => "Detach",
        Cancel => "Cancel",
        Channel => "Channel",
        Close => "Close",
        WithRawMode => "WithRawMode",
        Window => "Window",
        Send => "Send",
        DataGet => "DataGet",
        Receive => "Receive",
        Join => "Join",
        SetTimer => "SetTimer",
        CancelTimer => "CancelTimer",
        Sleep => "Sleep",
        Fix => "Fix",
        Data => "Data",
        Export => "Export",
        Use => "Use",
        Match => "Match",
        Dict => "Dict",
        Set => "Set",
        Assert => "Assert",
        Panic => "Panic",
        Todo => "Todo",
        Unreachable => "Unreachable",
    }
}

impl FormKind {
    /// 形式所属的可选能力; `None` 表示语言核心.
    #[must_use]
    pub const fn capability(self) -> Option<Capability> {
        match self {
            Self::Window => Some(Capability::Graphics),
            _ => None,
        }
    }
}

/// 全部特殊形式名.
pub fn special_form_names() -> impl Iterator<Item = &'static str> {
    SPECIAL_FORM_NAMES.iter().copied()
}
