//! 命令行用法与帮助.

use common::{run, stderr, stdout};

mod common;

fn assert_usage_error(args: &[&str], message: &str) {
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(2),
        "用法错误应返回退出码 2: {}",
        stderr(&output)
    );
    let text = stderr(&output);
    assert!(text.contains(message), "错误信息应包含 {message}: {text}");
    assert!(text.contains("用法:"), "错误信息应给出用法: {text}");
}

#[test]
fn help_and_version_cover_all_commands() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("ksl 编程语言"), "帮助应使用中文: {text}");
    assert!(text.contains("linear"), "帮助应列出子命令: {text}");
    #[cfg(feature = "lsp")]
    assert!(text.contains("lsp"), "帮助应列出语言服务器: {text}");
    #[cfg(not(feature = "lsp"))]
    assert!(
        !text.contains("lsp"),
        "关闭 lsp 功能后不应列出语言服务器: {text}"
    );

    let output = run(&["--version"]);
    assert!(output.status.success());
    assert!(stdout(&output).contains(env!("CARGO_PKG_VERSION")));

    for args in [["run", "--help"], ["lex", "--help"], ["lsp", "--help"]] {
        let output = run(&args);
        assert!(output.status.success());
    }
    let output = run(&["run", "--help"]);
    assert!(stdout(&output).contains("执行脚本或代码"));
    let output = run(&["help", "lex"]);
    assert!(stdout(&output).contains("输出词法记号序列"));
    let output = run(&["help", "lsp"]);
    assert!(stdout(&output).contains("启动语言服务器"));
}

#[cfg(not(feature = "lsp"))]
#[test]
fn disabled_lsp_reports_build_capability() {
    let output = run(&["lsp"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "未启用的 LSP 应以退出码 2 结束: {}",
        stderr(&output)
    );
    let text = stderr(&output);
    assert!(text.contains("未启用 LSP"), "应说明当前构建未启用: {text}");
}

#[test]
fn usage_errors_explain_the_problem() {
    assert_usage_error(&["frobnicate"], "未知子命令");
    assert_usage_error(&["--bogus"], "未知选项");
    let output = run(&["run"]);
    assert_eq!(output.status.code(), Some(2), "缺少入口应以退出码 2 结束");
    assert!(
        stderr(&output).contains("当前目录没有 ksl.toml"),
        "缺少入口应给出说明: {}",
        stderr(&output)
    );
    assert_usage_error(&["run", "a.ksl", "--code", "x"], "不能同时使用");
    assert_usage_error(&["run", "a.ksl", "b.ksl"], "多余的参数");
    assert_usage_error(&["run", "--code"], "缺少值");
}
