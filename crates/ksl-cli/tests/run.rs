//! `run` 子命令的输入形式与退出码.

use std::fmt::Write as _;

use common::{command, run, stderr, stdout};
use ksl_base::testutil::TempDir;

mod common;

#[test]
fn exit_sets_process_exit_code() {
    let output = run(&["run", "--code", "@Exit[3u8]"]);
    assert_eq!(
        output.status.code(),
        Some(3),
        "退出码应传达到进程: {}",
        stderr(&output)
    );

    let output = run(&["run", "--code", "@If[true, @Exit[4u8], nil]"]);
    assert_eq!(
        output.status.code(),
        Some(4),
        "程序根内的嵌套 @Exit 应传达到进程: {}",
        stderr(&output)
    );
}

#[test]
fn main_exit_sets_process_exit_code() {
    let root = TempDir::new("ksl_cli_main_exit_");
    let path = root.path().join("main.ksl");
    std::fs::write(&path, "@Main[@Exit[5u8]];").expect("主模块应可写入");
    let output = command()
        .arg("run")
        .arg(&path)
        .output()
        .expect("命令行应可启动");
    assert_eq!(
        output.status.code(),
        Some(5),
        "@Main 内的 @Exit 应传达到进程: {}",
        stderr(&output)
    );
}

#[test]
fn module_forms_are_rejected_for_code_input() {
    let output = run(&["run", "--code", "@Main[nil]"]);
    assert!(!output.status.success(), "命令行代码不应接受 @Main");
    assert!(
        stderr(&output).contains("@Main 只允许出现在模块中"),
        "错误信息应说明 @Main 只允许出现在模块中: {}",
        stderr(&output)
    );
}

#[test]
fn run_accepts_all_source_and_argument_forms() {
    let output = run(&[
        "run",
        "--code",
        r#"@If[EqualU64[@ListLength[Args[]], 2u64], Print["ok\n"], Print["bad\n"]]"#,
        "--",
        "a",
        "b",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "ok\n");

    let cases: &[&[&str]] = &[
        &["run", "-c", r#"Print["ok\n"]"#],
        &["run", r#"-cPrint["ok\n"]"#],
        &["run", "--code", r#"Print["ok\n"]"#],
        &["run", r#"--code=Print["ok\n"]"#],
    ];
    for args in cases {
        let output = run(args);
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(stdout(&output), "ok\n");
    }
}

#[cfg(unix)]
fn run_with_closed_stdout(args: &[&str]) -> (bool, String) {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;

    let mut child = command()
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("命令行应可启动");
    let stdout = child.stdout.take().expect("标准输出应可读");
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).expect("应可读取首行");
    drop(reader);

    let mut error = String::new();
    child
        .stderr
        .take()
        .expect("标准错误应可读")
        .read_to_string(&mut error)
        .expect("应可读取标准错误");
    let status = child.wait().expect("命令行应结束");
    (status.success(), error)
}

#[cfg(unix)]
#[test]
fn output_survives_closed_pipe() {
    let root = TempDir::new("ksl_cli_closed_pipe_");
    let path = root.path().join("big.ksl");
    let mut source = String::new();
    for i in 0..1000 {
        writeln!(source, "@Def[fn{i}, [n : i64] : i64, AddI64[n, {i}]];")
            .expect("写入字符串应成功");
    }
    std::fs::write(&path, source).expect("源文件应可写入");
    let path = path.to_str().expect("路径应为 UTF-8");

    for command in ["cps", "linear"] {
        let (success, error) = run_with_closed_stdout(&[command, path]);
        assert!(success, "{command} 应在管道关闭后正常结束: {error}");
        assert!(error.is_empty(), "{command} 不应输出错误: {error}");
    }

    let code = concat!(
        r#"@Def[loop, [n : i64] : nil, "#,
        r#"@If[LessOrEqualI64[n, 0], nil, "#,
        r#"@Block[Print["x"], loop[SubI64[n, 1]]]]]; loop[100000]"#
    );
    let (success, error) = run_with_closed_stdout(&["run", "--code", code]);
    assert!(success, "Print 应在管道关闭后正常结束: {error}");
    assert!(error.is_empty(), "Print 不应输出错误: {error}");
}
