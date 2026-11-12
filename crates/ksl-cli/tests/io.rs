//! 标准输入端到端测试.

use common::{assert_stdout_contains, run_with_input};

mod common;

const READ_LINE: &str = r#"
Print["before\n"];
Print["> "];
@Match[ReadLineFromStdio[Stdin[]], {
  (/Ok[result], @Match[result, {
    (/Some[line], Print[f"{line}\n"]),
    (/None[], Print["eof\n"])
  }]),
  (/Err[_], nil)
}]
"#;

#[test]
fn read_line_returns_input_line() {
    let output = run_with_input(&["run", "--code", READ_LINE], "hello\n");
    assert_stdout_contains(&output, "before\n> hello");
}

#[test]
fn read_line_reports_eof() {
    let output = run_with_input(&["run", "--code", READ_LINE], "");
    assert_stdout_contains(&output, "> eof");
}
