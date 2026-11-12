//! 测试辅助; 实现位于前端与基础层.

pub use ksl_base::testutil::TempDir;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_frontend::ast::Program;
pub use ksl_frontend::testutil::parse;
use ksl_value::value::Value;

use crate::runtime::scheduler::Scheduler;

/// 运行测试程序; 程序尾部是 `@Main` 时随后执行入口语句.
///
/// 类型检查在本函数内完成.
///
/// # Errors
///
/// 类型检查, 程序执行或 `@Main` 运行失败时返回运行时错误.
pub fn run_program(
    scheduler: &mut Scheduler,
    session: &mut ksl_frontend::check::Session,
    program: &Program,
) -> Result<Value, Error> {
    let mut program = program.clone();
    let main = ksl_compile::take_main(&mut program);
    let checked = session
        .check_typed(&program, main.as_ref())
        .map_err(|err| Error::internal(format!("类型检查失败: {}", err.title())))?;
    run_checked(scheduler, &checked)
}

/// 运行一个 typed 程序; 含 `@Main` 时随后执行入口语句.
///
/// 失败时回滚全局绑定. 本函数供测试与脚本用例复用, 不属于运行时执行边界.
///
/// # Errors
///
/// 顶层 Prelude, `@Main` 的运行时错误或 `@Exit` 在此返回.
pub fn run_checked(
    scheduler: &mut Scheduler,
    program: &ksl_typed::CheckedProgram,
) -> Result<Value, Error> {
    let checkpoint = scheduler.snapshot_globals();
    let mut result = scheduler.run_linear(ksl_ir::compile(program));
    if result.is_ok()
        && let Some(main) = &program.main
    {
        let ksl_typed::ExprKind::MainBlock(stmts) = &main.kind else {
            return Err(Error::internal("@Main 入口形态不符"));
        };
        let entry = ksl_typed::Program {
            stmts: stmts.clone(),
            tail: None,
            main: None,
        };
        result = scheduler.run_linear_execution(ksl_ir::compile_local(&entry));
    }
    if result.is_err() {
        scheduler.restore_globals(checkpoint);
    }
    result
}
