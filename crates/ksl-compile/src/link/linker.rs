//! 模块图链接与检查.

use std::collections::HashMap;

use ksl_catalog::capability::Capabilities;
use ksl_diagnostics::error::KslError;
use ksl_frontend::ast::{ExportItem, Expr, ExprKind, Program, Special};
use ksl_frontend::check::{DataTable, Session, TypeDeclCollector, TypeEnv, TypeTarget};

use super::exports::{check_export_type, visible_types};
use super::imports::ModuleLink;
use super::main::{normalize_main, take_main};
use super::{CheckedGraph, CheckedModule, ModuleInterface, ValueTypes};
use crate::cache::CompileCache;
use crate::graph::{ModuleGraph, ModuleId, ModuleUnit};

/// 模块检查结果: 导出值类型, typed 程序与可见 Data 声明.
type ModuleCheck = (ValueTypes, ksl_typed::CheckedProgram, DataTable);

struct Linker {
    interfaces: imbl::HashMap<ModuleId, ModuleInterface>,
    capabilities: Capabilities,
}

/// 链接并检查模块图, 复用会话编译缓存中的接口.
pub(crate) fn link_and_check_cached(
    graph: ModuleGraph,
    cache: &CompileCache,
) -> Result<CheckedGraph, KslError> {
    let (root, _root_dir, order, mut units) = graph.into_modules();
    let mut linker = Linker {
        interfaces: cache.interfaces.clone(),
        capabilities: cache.capabilities(),
    };
    let mut linked_modules = HashMap::new();
    for id in &order {
        let unit = units.remove(id).ok_or_else(|| {
            KslError::internal(format!("模块顺序包含未载入的模块: {id}"), None)
        })?;
        let module = linker.link_module(&unit)?;
        linked_modules.insert(id.clone(), module);
    }
    Ok(CheckedGraph {
        root,
        order,
        modules: linked_modules,
        capabilities: cache.capabilities(),
    })
}

impl Linker {
    // 模块链接步骤对应 `docs/topics/language/modules.md`.
    fn link_module(&mut self, unit: &ModuleUnit) -> Result<CheckedModule, KslError> {
        let mut link = ModuleLink::new(unit, self.capabilities)?;
        link.collect_imports(unit, &self.interfaces)?;
        let value_refs = link.collect_value_refs(unit);
        let mut interface = link.collect_exports(&unit.exports, &value_refs)?;

        let mut program = unit.program.clone();
        normalize_main(&mut program, unit.id.as_str())?;
        strip_declarations(&mut program);
        let main = take_main(&mut program);

        let (value_types, checked, data) = Self::check_module(
            unit,
            &program,
            main.as_ref(),
            &interface,
            &link,
            self.capabilities,
        )?;
        interface.value_types = value_types;
        for target in interface.types.values() {
            let TypeTarget::Data(_) = target.target() else {
                continue;
            };
            let info = data.get(&target.full).ok_or_else(|| {
                KslError::internal(
                    format!("导出类型缺少声明: {}", target.full),
                    Some(target.span),
                )
            })?;
            interface.type_decls.insert(target.full.clone(), info.clone());
        }

        self.interfaces.insert(unit.id.clone(), interface.clone());
        let ModuleLink {
            imports,
            imported_value_types,
            imported_bindings,
            imported_data,
            ..
        } = link;
        Ok(CheckedModule {
            id: unit.id.clone(),
            path: unit.path.clone(),
            program: checked,
            imports,
            imported_value_types,
            imported_bindings,
            imported_data,
            interface,
        })
    }

    /// 规范后的模块程序与导入接口一起检查, 返回值类型, typed 程序与 Data 表.
    fn check_module(
        unit: &ModuleUnit,
        program: &ksl_frontend::ast::Program,
        main: Option<&Expr>,
        interface: &ModuleInterface,
        link: &ModuleLink,
        capabilities: Capabilities,
    ) -> Result<ModuleCheck, KslError> {
        // 检查环境只装内置声明, 导入声明与本模块声明.
        let mut type_env =
            TypeEnv::with_data(DataTable::with_capabilities(capabilities), capabilities);
        if let Some((name, binding)) = type_env.bindings_mut().merge(&link.bindings) {
            return Err(KslError::duplicate_import(&name, binding.span));
        }
        type_env.data_mut().merge(&link.imported_data);
        let collected =
            TypeDeclCollector::new(&mut type_env, capabilities).collect(program, |name| {
                link.type_refs
                    .get(&name)
                    .expect("本地 Data 声明已登记")
                    .full
                    .clone()
            });
        if let Err(error) = collected {
            return Err(error.with_type_names(type_env.type_names()));
        }
        let module_dir = unit
            .path
            .parent()
            .map_or_else(String::new, |dir| dir.to_string_lossy().into_owned());
        let mut session = Session::for_module(
            type_env,
            link.imported_value_types.clone(),
            module_dir,
            capabilities,
        );
        let checked = session.check_loaded_typed_in_place(program, main)?;
        let data = session.type_env().data().clone();
        let value_types = collect_value_types(unit, interface, link, &session)?;

        let type_names = link.type_names();
        let visible = visible_types(interface, capabilities);
        for item in &unit.exports {
            match item {
                ExportItem::Value(name) => {
                    let span = name.span;
                    let ty = value_types.get(&name.node).ok_or_else(|| {
                        KslError::internal(
                            format!("导出值缺少类型: {}", name.node.as_str()),
                            Some(span),
                        )
                    })?;
                    check_export_type(ty, &visible, &type_names, span)?;
                },
                ExportItem::Type(name) => {
                    let target = interface.types.get(&name.node).ok_or_else(|| {
                        KslError::internal(
                            format!("导出类型缺少接口: {}", name.node.as_str()),
                            Some(name.span),
                        )
                    })?;
                    let TypeTarget::Data(_) = target.target() else {
                        continue;
                    };
                    let info = data.get(&target.full).ok_or_else(|| {
                        KslError::internal(
                            format!("导出类型缺少声明: {}", target.full),
                            Some(name.span),
                        )
                    })?;
                    for fields in info.variants.values() {
                        for field in fields {
                            check_export_type(field, &visible, &type_names, name.span)?;
                        }
                    }
                },
            }
        }
        Ok((value_types, checked, data))
    }
}

/// 移除只参与链接的顶层声明; 类型名保留原样, 由检查器按绑定解析.
fn strip_declarations(program: &mut Program) {
    program.stmts.retain(|stmt| {
        !matches!(
            &stmt.node,
            ExprKind::Special(Special::Export { .. } | Special::Use { .. })
        )
    });
    if program.tail.as_ref().is_some_and(|tail| {
        matches!(
            &tail.node,
            ExprKind::Special(Special::Export { .. } | Special::Use { .. })
        )
    }) {
        program.tail = None;
    }
}

/// 汇总接口值的类型.
fn collect_value_types(
    unit: &ModuleUnit,
    interface: &ModuleInterface,
    link: &ModuleLink,
    session: &Session,
) -> Result<ValueTypes, KslError> {
    let mut value_types = HashMap::new();
    for (name, target) in &interface.values {
        let ty = if target.module == unit.id {
            session.value_type(&target.name)
        } else {
            link.imported_value_types.get(name).cloned()
        };
        let ty = ty.ok_or_else(|| {
            KslError::internal(format!("接口值缺少类型: {}", name.as_str()), None)
        })?;
        value_types.insert(name.clone(), ty);
    }
    Ok(value_types)
}
