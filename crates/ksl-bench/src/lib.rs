//! 进程内基准的编译与执行辅助.
//!
//! 每个用例只编译一次, 测量时在新调度器上重复执行.
//! 用例结果由 `.ksl` 文件内的 `@Assert` 校验, 失败即中止.
//! 执行路径与脚本测试一致: 顶层语句在模块初始化上下文运行,
//! 存在 `@Main` 时随后执行入口语句.

use std::fs;
use std::path::{Path, PathBuf};

use ksl_base::source::Sources;
use ksl_catalog::capability::Capabilities;
use ksl_compile::{normalize_main, take_main};
use ksl_diagnostics::diagnostic::{render_error, render_runtime_error};
use ksl_frontend::check::Session;
use ksl_frontend::parser::parse_text;
use ksl_frontend::validate::{self, SourceKind};
use ksl_plan::Program;
use ksl_runtime::Scheduler;
use ksl_typed::ExprKind;

/// 一个编译完成的基准用例.
pub struct Fixture {
    name: String,
    /// 源文本; 只用于渲染运行时诊断.
    sources: Sources,
    plan: Program,
    entry: Option<Program>,
}

impl Fixture {
    /// 用例名, 取自文件名.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 在新调度器上执行一次.
    ///
    /// # Errors
    ///
    /// 程序失败时返回渲染后的诊断.
    pub fn run(&self) -> Result<(), String> {
        let mut scheduler = Scheduler::new();
        let mut result = scheduler.run_linear(self.plan.clone());
        if result.is_ok()
            && let Some(entry) = &self.entry
        {
            result = scheduler.run_linear_execution(entry.clone());
        }
        scheduler.shutdown();
        result
            .map(|_| ())
            .map_err(|error| render_runtime_error(&self.sources, &error))
    }
}

/// 工作区 `bench` 目录下的全部用例, 按文件名排序.
///
/// # Errors
///
/// 目录不可读时返回错误.
pub fn cases() -> Result<Vec<PathBuf>, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("bench");
    let mut paths = Vec::new();
    for entry in
        fs::read_dir(&root).map_err(|error| format!("读取 {} 失败: {error}", root.display()))?
    {
        let path = entry
            .map_err(|error| format!("读取 {} 失败: {error}", root.display()))?
            .path();
        if path.extension().is_some_and(|ext| ext == "ksl") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// 读取并编译一个用例.
///
/// # Errors
///
/// 读取, 解析, 校验, 类型检查或降级失败时返回渲染后的诊断.
pub fn compile(path: &Path) -> Result<Fixture, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("{}: 读取失败: {error}", path.display()))?;
    let name = path.file_stem().map_or_else(
        || "case".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let mut sources = Sources::default();
    let source = sources.add(path.display().to_string(), text);
    let mut program = parse_text(sources.text(source), source).map_err(|error| {
        format!(
            "{}: 解析失败:\n{}",
            path.display(),
            render_error(&sources, &error)
        )
    })?;
    validate::validate(&program, SourceKind::Module).map_err(|error| {
        format!(
            "{}: 校验失败:\n{}",
            path.display(),
            render_error(&sources, &error)
        )
    })?;
    normalize_main(&mut program, &name).map_err(|error| {
        format!(
            "{}: 模块处理失败:\n{}",
            path.display(),
            render_error(&sources, &error)
        )
    })?;
    let main = take_main(&mut program);
    let mut session = Session::with_capabilities(Capabilities::all());
    let checked = session.check_typed(&program, main.as_ref()).map_err(|error| {
        format!(
            "{}: 类型检查失败:\n{}",
            path.display(),
            render_error(&sources, &error)
        )
    })?;
    let plan = ksl_ir::compile(&checked);
    let entry = match &checked.main {
        Some(main) => {
            let ExprKind::MainBlock(stmts) = &main.kind else {
                return Err(format!("{}: @Main 入口形态不符", path.display()));
            };
            let entry = ksl_typed::Program {
                stmts: stmts.clone(),
                tail: None,
                main: None,
            };
            Some(ksl_ir::compile_local(&entry))
        },
        None => None,
    };
    Ok(Fixture {
        name,
        sources,
        plan,
        entry,
    })
}
