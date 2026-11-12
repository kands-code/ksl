//! 导出可见性与模块类型表.

use std::collections::HashSet;

use ksl_base::display::TypeNames;
use ksl_base::name::Name;
use ksl_base::source::Span;
use ksl_base::types::Type;
use ksl_catalog::capability::Capabilities;
use ksl_catalog::reserved;
use ksl_diagnostics::error::KslError;

use super::ModuleInterface;

/// 导出类型与当前能力启用的内置 Data 与不透明类型; 供导出签名检查.
pub(super) fn visible_types(
    exports: &ModuleInterface,
    capabilities: Capabilities,
) -> HashSet<Name> {
    let mut visible: HashSet<Name> = exports
        .types
        .values()
        .map(|target| target.full.clone())
        .collect();
    // 当前能力启用的内置 Data 与不透明类型始终可见.
    visible.extend(reserved::builtin_data_type_names_enabled(capabilities).map(Name::new));
    visible.extend(reserved::builtin_opaque_type_names_enabled(capabilities).map(Name::new));
    visible
}

/// 导出签名中的 Data 类型必须已导出或为内置类型. 不透明类型均为内置.
pub(super) fn check_export_type(
    ty: &Type,
    visible: &HashSet<Name>,
    names: &TypeNames,
    span: Span,
) -> Result<(), KslError> {
    match ty {
        Type::Data(name) | Type::Opaque(name) => {
            if visible.contains(name) {
                Ok(())
            } else {
                let display = names.resolve(name);
                Err(KslError::export_private_type(&display, span))
            }
        },
        Type::Fn(params, ret) => {
            for param in params.iter() {
                check_export_type(param, visible, names, span)?;
            }
            check_export_type(ret, visible, names, span)
        },
        other => {
            if let Some(args) = other.type_args() {
                for arg in args {
                    check_export_type(arg, visible, names, span)?;
                }
            }
            Ok(())
        },
    }
}
