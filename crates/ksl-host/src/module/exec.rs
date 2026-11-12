//! 模块执行: 按依赖顺序在独立环境中执行模块, 再绑定导出值.

use std::collections::HashMap;

use ksl_base::name::Name;
use ksl_compile::{CheckedGraph, CheckedModule, ModuleId};
use ksl_diagnostics::error::RuntimeError;
use ksl_frontend::check::ModuleContext;
use ksl_runtime::Scheduler;
use ksl_typed::ExprKind;
use ksl_value::value::{Env, Value};

use super::{InstanceCache, ModuleInstance, value_roots};

/// 根模块全局环境的处置方式.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootEnv {
    /// 只保留导出值. 根模块只看到导入值, 执行后全局环境只余导出值.
    OnlyExports,
    /// 保留全部绑定. 根模块看到既有绑定与导入值, 执行后全局环境叠加新绑定.
    KeepBindings,
}

/// 一次根加载的执行结果.
pub struct Execution {
    pub main_value: Value,
    pub context: ModuleContext,
}

/// 执行已检查的模块图; 根模块执行后只保留导出值.
///
/// # Errors
///
/// 任一模块的运行时错误或 `@Exit`.
#[cfg(test)]
pub fn execute(
    scheduler: &mut Scheduler,
    graph: &CheckedGraph,
) -> Result<Execution, RuntimeError> {
    execute_with_cache(
        scheduler,
        graph,
        RootEnv::OnlyExports,
        true,
        &mut InstanceCache::new(),
    )
}

/// 执行已检查的模块图, 复用会话运行缓存中的导出值.
///
/// 新模块执行成功后把导出值写回缓存; 失败时缓存保持不变.
///
/// 函数返回后继续执行时, 调用方须把缓存导出值登记为环回收根.
///
/// # Errors
///
/// 任一模块的运行时错误或 `@Exit`.
pub fn execute_with_cache(
    scheduler: &mut Scheduler,
    graph: &CheckedGraph,
    root_env: RootEnv,
    run_main: bool,
    cache: &mut InstanceCache,
) -> Result<Execution, RuntimeError> {
    let base = match root_env {
        RootEnv::OnlyExports => Env::new(),
        RootEnv::KeepBindings => scheduler.globals().clone(),
    };
    let values = cache.instances.clone();
    let mut run = ModuleRun {
        graph,
        base,
        values,
        main_value: None,
        main_globals: Env::new(),
        run_main,
    };
    if let Err(err) = run.run(scheduler) {
        // 失败时回滚全局绑定, 导入值与模块副作用留下的绑定一并撤销.
        scheduler.set_globals(run.base);
        return Err(err);
    }
    let ModuleRun {
        mut values,
        main_value,
        main_globals,
        ..
    } = run;
    // 保留全部绑定时沿用根模块执行后的全局环境.
    if root_env == RootEnv::OnlyExports {
        scheduler.set_globals(main_globals);
    }
    let context = match root_env {
        RootEnv::OnlyExports => graph.main_context(),
        RootEnv::KeepBindings => graph.import_context(),
    };
    // 根模块不是可被导入的模块, 不进入会话缓存.
    values.remove(&graph.root);
    cache.update_values(values);
    Ok(Execution {
        main_value: main_value.unwrap_or(Value::Nil),
        context,
    })
}

/// 一次模块图执行的可变状态.
struct ModuleRun<'a> {
    graph: &'a CheckedGraph,
    base: Env,
    values: imbl::HashMap<ModuleId, ModuleInstance>,
    main_value: Option<Value>,
    main_globals: Env,
    run_main: bool,
}

impl ModuleRun<'_> {
    /// 按依赖顺序执行模块, 并把导出值交给后继模块.
    fn run(&mut self, scheduler: &mut Scheduler) -> Result<(), RuntimeError> {
        for id in &self.graph.order {
            let module = self
                .graph
                .get(id)
                .ok_or_else(|| RuntimeError::internal("模块图缺少已链接模块"))?;
            let imports = module_imports(module, &self.values)?;
            let env = if *id == self.graph.root {
                // KeepBindings 下根模块沿用既有绑定, 导入值并入其中.
                merge_envs(&self.base, &imports)
            } else {
                imports
            };
            scheduler.set_globals(env);
            // 执行中途收集时, 已执行模块的导出值可能只存在于 values 与 base 中.
            let _base_scope = scheduler.root_env_scope(&self.base);
            let _values_scope = scheduler.root_scope(value_roots(&self.values));
            let init_mark = scheduler.module_init_mark();
            let value = scheduler.run_linear(ksl_ir::compile(&module.program));
            scheduler.finish_module_init(init_mark);
            let value = value?;
            if *id == self.graph.root {
                if let Some(main) = &module.program.main {
                    let ExprKind::MainBlock(stmts) = &main.kind else {
                        return Err(RuntimeError::internal("@Main 入口形态不符"));
                    };
                    if self.run_main {
                        let program = ksl_typed::Program {
                            stmts: stmts.clone(),
                            tail: None,
                            main: None,
                        };
                        scheduler.run_linear_execution(ksl_ir::compile_local(&program))?;
                    }
                    // 顶层语句的值不作为程序结果.
                    self.main_value = Some(Value::Nil);
                } else {
                    self.main_value = Some(value);
                }
            }
            let exports = module_exports(module, scheduler, &self.values)?;
            if *id == self.graph.root {
                self.main_globals = env_from_values(&exports);
            }
            self.values.insert(id.clone(), ModuleInstance { exports });
        }
        Ok(())
    }
}

/// 合并两个全局环境; 后者覆盖同名项.
fn merge_envs(base: &Env, extra: &Env) -> Env {
    let mut env = base.clone();
    for (name, value) in extra {
        env.insert(name.clone(), value.clone());
    }
    env
}

fn module_imports(
    module: &CheckedModule,
    values: &imbl::HashMap<ModuleId, ModuleInstance>,
) -> Result<Env, RuntimeError> {
    let mut env = Env::new();
    for (local, target) in &module.imports {
        let value = values
            .get(&target.module)
            .and_then(|instance| instance.exports.get(&target.name))
            .ok_or_else(|| RuntimeError::internal("导入值尚未执行"))?;
        env.insert(local.clone(), value.clone());
    }
    Ok(env)
}

fn module_exports(
    module: &CheckedModule,
    scheduler: &Scheduler,
    values: &imbl::HashMap<ModuleId, ModuleInstance>,
) -> Result<HashMap<Name, Value>, RuntimeError> {
    let mut exports = HashMap::new();
    for (name, target) in &module.interface.values {
        let value = if target.module == module.id {
            scheduler
                .globals()
                .get(&target.name)
                .cloned()
                .ok_or_else(|| RuntimeError::internal("本地导出值尚未绑定"))?
        } else {
            values
                .get(&target.module)
                .and_then(|instance| instance.exports.get(&target.name))
                .cloned()
                .ok_or_else(|| RuntimeError::internal("依赖模块导出值缺失"))?
        };
        exports.insert(name.clone(), value);
    }
    Ok(exports)
}

fn env_from_values(values: &HashMap<Name, Value>) -> Env {
    values
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}
