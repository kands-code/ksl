//! 本机命令: 语言层入口与平台相关行为.
//!
//! 脚本用例不按平台筛选, 命令测试限定在 Unix.

#![cfg(unix)]

use common::{parse, run_program};
use ksl_frontend::check::Session;
use ksl_runtime::Scheduler;

mod common;

fn run(source: &str) {
    let program = parse(source).expect("脚本应可解析");
    let mut session = Session::new();
    let mut scheduler = Scheduler::new();
    let result = run_program(&mut scheduler, &mut session, &program);
    scheduler.shutdown();
    assert!(result.is_ok(), "脚本应正常结束: {result:?}");
}

#[test]
fn command_captures_status_and_output() {
    run(r#"
@Main[
  @Let[out, @Match[RunCommand["sh", {"-c", "printf hello; printf oops >&2; exit 3"}, {}], {
    (Result/Ok[output], output),
    (Result/Err[_], @Panic["命令启动失败"])
  }]],
  @Assert[
    @Match[CommandOutputStatus[out], {
      (CommandStatus/Exit[code], EqualU64[code, 3u64]),
      (_, false)
    }],
    "非零退出码由状态返回"
  ],
  @Assert[
    EqualString[@ResultGet[DecodeUtf8[CommandOutputStdout[out]], ""], "hello"],
    "标准输出"
  ],
  @Assert[
    EqualString[@ResultGet[DecodeUtf8[CommandOutputStderr[out]], ""], "oops"],
    "标准错误"
  ]
]
"#);
}

#[test]
fn command_feeds_text_input() {
    run(r#"
@Main[
  @Let[out, @Match[RunCommand["sh", {"-c", "cat"}, {
    CommandOption/Input[CommandInput/Text["hello\n"]]
  }], {
    (Result/Ok[output], output),
    (Result/Err[_], @Panic["命令启动失败"])
  }]],
  @Assert[
    EqualString[@ResultGet[DecodeUtf8[CommandOutputStdout[out]], ""], "hello\n"],
    "标准输入写入后关闭"
  ]
]
"#);
}

#[test]
fn duplicate_command_option_is_rejected() {
    run(r#"
@Main[
  @Assert[
    @Match[RunCommand["sh", {"-c", "true"}, {
      CommandOption/Cwd["."],
      CommandOption/Cwd["."]
    }], {
      (Result/Ok[_], false),
      (Result/Err[error], @Match[error, {
        (CommandError/DuplicateOption[name], EqualString[name, "Cwd"]),
        (_, false)
      }])
    }],
    "重复选项返回 DuplicateOption"
  ]
]
"#);
}
