//! catalog 内部声明式宏.

/// 由 pure 与 effect 两组内置函数生成编号, 名单与元数据表.
macro_rules! capability_builtins {
    (
        $name:ident,
        $doc:literal,
        pure { $($pure:ident : $pure_sig:expr),* $(,)? }
        effect { $($effect:ident : $effect_sig:expr),* $(,)? }
    ) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($pure,)*
            $($effect,)*
        }

        impl $name {
            /// 全部内置函数, 顺序与元数据表一致.
            pub const ALL: &'static [Self] = &[
                $(Self::$pure,)*
                $(Self::$effect,)*
            ];

            /// 元数据表下标.
            #[must_use]
            pub const fn index(self) -> usize {
                self as usize
            }

            /// 源码名.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$pure => stringify!($pure),)*
                    $(Self::$effect => stringify!($effect),)*
                }
            }
        }

        static TABLE: std::sync::LazyLock<Vec<$crate::builtin::BuiltinSpec>> =
            std::sync::LazyLock::new(|| {
                vec![
                    $(
                        $crate::builtin::BuiltinSpec {
                            name: stringify!($pure),
                            signature: $pure_sig,
                            kind: $crate::builtin::BuiltinKind::Pure,
                        },
                    )*
                    $(
                        $crate::builtin::BuiltinSpec {
                            name: stringify!($effect),
                            signature: $effect_sig,
                            kind: $crate::builtin::BuiltinKind::Effect,
                        },
                    )*
                ]
            });

        /// 全部内置函数元数据, 顺序即编号.
        pub fn specs() -> impl Iterator<Item = &'static $crate::builtin::BuiltinSpec> {
            TABLE.iter()
        }

        /// 按编号取元数据.
        #[must_use]
        pub fn spec_of(id: $name) -> &'static $crate::builtin::BuiltinSpec {
            &TABLE[id.index()]
        }

        /// 按名字查内置函数编号.
        #[must_use]
        pub fn id(symbol: &ksl_base::name::Name) -> Option<$name> {
            static INDEX: std::sync::LazyLock<
                std::collections::HashMap<ksl_base::name::Name, $name>,
            > = std::sync::LazyLock::new(|| {
                $name::ALL
                    .iter()
                    .map(|id| (ksl_base::name::Name::new(id.name()), *id))
                    .collect()
            });
            INDEX.get(symbol).copied()
        }

        /// 内置函数是否为纯函数.
        #[must_use]
        pub fn is_pure(id: $name) -> bool {
            spec_of(id).kind == $crate::builtin::BuiltinKind::Pure
        }
    };
}

pub(crate) use capability_builtins;
