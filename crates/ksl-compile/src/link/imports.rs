//! 单模块的导入与导出收集.
//!
//! 收集 `@Use` 别名与 `@Export`; 链接与检查由父模块继续处理.

use std::collections::HashMap;

use ksl_base::display::TypeNames;
use ksl_base::name::Name;
use ksl_base::source::Span;
use ksl_catalog::capability::Capabilities;
use ksl_diagnostics::error::KslError;
use ksl_frontend::ast::{ExportItem, Spanned, UseItem};
use ksl_frontend::check::{DataTable, TypeBinding, TypeBindings};

use super::{
    ModuleInterface, TypeRef, ValueRef, ValueTypes, check_local_name, insert_type_import,
    insert_value_import, local_type_names, local_value_names,
};
use crate::graph::{ModuleId, ModuleUnit};

/// 单模块链接中导入与导出阶段的状态.
pub(super) struct ModuleLink {
    capabilities: Capabilities,
    pub(super) type_refs: HashMap<Name, TypeRef>,
    pub(super) imports: HashMap<Name, ValueRef>,
    pub(super) imported_value_types: ValueTypes,
    /// 导入类型的可见名绑定.
    pub(super) bindings: TypeBindings,
    /// 仅导入的类型名绑定; 供行内 `@Use` 并入会话.
    pub(super) imported_bindings: TypeBindings,
    /// 导入 Data 类型的声明; 按真实身份索引.
    pub(super) imported_data: DataTable,
}

impl ModuleLink {
    /// 收集本地类型名, 建立可见名到真实类型的映射.
    pub(super) fn new(unit: &ModuleUnit, capabilities: Capabilities) -> Result<Self, KslError> {
        let mut type_refs = HashMap::new();
        for (name, span) in local_type_names(&unit.program)? {
            check_local_name(&name, span, capabilities)?;
            type_refs.insert(
                name.clone(),
                TypeRef {
                    full: Name::new(unit.id.full_name(name.as_str())),
                    module: unit.id.clone(),
                    name,
                    span,
                },
            );
        }
        Ok(Self {
            capabilities,
            type_refs,
            imports: HashMap::new(),
            imported_value_types: HashMap::new(),
            bindings: TypeBindings::new(),
            imported_bindings: TypeBindings::new(),
            imported_data: DataTable::new(),
        })
    }

    /// 把 `@Use` 解析为导入值, 导入类型与本地别名.
    pub(super) fn collect_imports(
        &mut self,
        unit: &ModuleUnit,
        interfaces: &imbl::HashMap<ModuleId, ModuleInterface>,
    ) -> Result<(), KslError> {
        for import in &unit.uses {
            let interface = interfaces.get(&import.target).ok_or_else(|| {
                KslError::internal(
                    format!("导入模块尚未链接: {}", import.target),
                    Some(import.span),
                )
            })?;
            for item in &import.items {
                match item {
                    UseItem::Value(name) => {
                        self.import_value(interface, &import.target, name)?;
                    },
                    UseItem::Rename { from, to } => {
                        self.import_value_rename(interface, &import.target, from, to)?;
                    },
                    UseItem::Type(name) => {
                        self.import_type(interface, &import.target, name)?;
                    },
                    UseItem::TypeRename { from, to } => {
                        self.import_type_rename(interface, &import.target, from, to)?;
                    },
                }
            }
        }
        Ok(())
    }

    /// 复制导入 Data 类型的声明.
    fn import_decl(
        &mut self,
        interface: &ModuleInterface,
        target: &TypeRef,
        span: Span,
    ) -> Result<(), KslError> {
        let info = interface.type_decls.get(&target.full).ok_or_else(|| {
            KslError::internal(format!("类型缺少声明: {}", target.full), Some(span))
        })?;
        self.imported_data.insert(target.full.clone(), info.clone());
        Ok(())
    }

    fn import_value(
        &mut self,
        interface: &ModuleInterface,
        target: &ModuleId,
        name: &Spanned<Name>,
    ) -> Result<(), KslError> {
        let local = name.node.clone();
        check_local_name(&local, name.span, self.capabilities)?;
        let value = interface
            .value(&local)
            .cloned()
            .ok_or_else(|| KslError::import_not_exported(target.as_str(), &local, name.span))?;
        insert_value_import(&mut self.imports, local.clone(), value, name.span)?;
        if let Some(ty) = interface.value_types.get(&local) {
            self.imported_value_types.insert(local.clone(), ty.clone());
        }
        Ok(())
    }

    fn import_value_rename(
        &mut self,
        interface: &ModuleInterface,
        target: &ModuleId,
        from: &Spanned<Name>,
        to: &Spanned<Name>,
    ) -> Result<(), KslError> {
        check_local_name(&to.node, to.span, self.capabilities)?;
        let value = interface.value(&from.node).cloned().ok_or_else(|| {
            KslError::import_not_exported(target.as_str(), &from.node, from.span)
        })?;
        insert_value_import(&mut self.imports, to.node.clone(), value, to.span)?;
        if let Some(ty) = interface.value_types.get(&from.node) {
            self.imported_value_types.insert(to.node.clone(), ty.clone());
        }
        Ok(())
    }

    fn import_type(
        &mut self,
        interface: &ModuleInterface,
        target: &ModuleId,
        name: &Spanned<Name>,
    ) -> Result<(), KslError> {
        let local = name.node.clone();
        check_local_name(&local, name.span, self.capabilities)?;
        let value = interface
            .type_ref(&local)
            .cloned()
            .ok_or_else(|| KslError::import_not_exported(target.as_str(), &local, name.span))?;
        insert_type_import(&mut self.type_refs, local.clone(), value.clone(), name.span)?;
        self.import_decl(interface, &value, name.span)?;
        let binding = TypeBinding::new(value.target(), name.span);
        self.imported_bindings.insert(local.clone(), binding.clone());
        self.bindings.insert(local, binding);
        Ok(())
    }

    fn import_type_rename(
        &mut self,
        interface: &ModuleInterface,
        target: &ModuleId,
        from: &Spanned<Name>,
        to: &Spanned<Name>,
    ) -> Result<(), KslError> {
        check_local_name(&to.node, to.span, self.capabilities)?;
        let value = interface.type_ref(&from.node).cloned().ok_or_else(|| {
            KslError::import_not_exported(target.as_str(), &from.node, from.span)
        })?;
        insert_type_import(&mut self.type_refs, to.node.clone(), value.clone(), to.span)?;
        self.import_decl(interface, &value, to.span)?;
        let binding = TypeBinding::new(value.target(), to.span);
        self.imported_bindings.insert(to.node.clone(), binding.clone());
        self.bindings.insert(to.node.clone(), binding);
        Ok(())
    }

    /// 本地值定义遮蔽同名导入值.
    pub(super) fn collect_value_refs(&self, unit: &ModuleUnit) -> HashMap<Name, ValueRef> {
        let mut value_refs = self.imports.clone();
        for (name, _span) in local_value_names(&unit.program) {
            value_refs.insert(
                name.clone(),
                ValueRef {
                    module: unit.id.clone(),
                    name,
                },
            );
        }
        value_refs
    }

    /// 模块内真实名到可见名的显示表; 供导出签名检查使用.
    #[must_use]
    pub(super) fn type_names(&self) -> TypeNames {
        let mut aliases: Vec<(Name, Name, Span)> = self
            .type_refs
            .iter()
            .map(|(local, target)| (target.full.clone(), local.clone(), target.span))
            .collect();
        // 同一真实类型的多个可见名按声明或导入位置取第一个.
        aliases.sort_by_key(|(_, _, span)| (span.start, span.end));
        TypeNames::new(aliases.into_iter().map(|(full, local, _)| (full, local)))
    }

    /// 汇总普通导出, 并校验重复与未知名.
    pub(super) fn collect_exports(
        &self,
        exports: &[ExportItem],
        value_refs: &HashMap<Name, ValueRef>,
    ) -> Result<ModuleInterface, KslError> {
        let mut interface = ModuleInterface::default();
        for item in exports {
            match item {
                ExportItem::Value(name) => {
                    let Some(target) = value_refs.get(&name.node).cloned() else {
                        return Err(KslError::export_unknown(&name.node, name.span));
                    };
                    if interface.values.insert(name.node.clone(), target).is_some() {
                        return Err(KslError::duplicate_export(&name.node, name.span));
                    }
                },
                ExportItem::Type(name) => {
                    let Some(target) = self.type_refs.get(&name.node).cloned() else {
                        return Err(KslError::export_unknown(&name.node, name.span));
                    };
                    if interface.types.insert(name.node.clone(), target).is_some() {
                        return Err(KslError::duplicate_export(&name.node, name.span));
                    }
                },
            }
        }
        Ok(interface)
    }
}
