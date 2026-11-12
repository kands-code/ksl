//! 运行时错误的种类断言.
//!
//! 错误编号由枚举顺序生成, 不是稳定契约; 本文件按 `ErrorKind` 断言错误语义.

use common::{parse, run_program};
use ksl_diagnostics::error::{ErrorKind, RuntimeError};
use ksl_frontend::check::Session;
use ksl_runtime::Scheduler;

mod common;

fn run_error(source: &str) -> ErrorKind {
    let program = parse(source).expect("脚本应可解析");
    let mut session = Session::new();
    let mut scheduler = Scheduler::new();
    let result = run_program(&mut scheduler, &mut session, &program);
    scheduler.shutdown();
    match result {
        Err(RuntimeError::Runtime(error)) => {
            error.kind().cloned().expect("运行时错误应来自错误目录")
        },
        other => panic!("期望运行时错误, 实际 {other:?}"),
    }
}

macro_rules! assert_error {
    ($source:expr, $pattern:pat) => {{
        let kind = run_error($source);
        assert!(
            matches!(kind, $pattern),
            "错误种类不符: {kind:?}\n源码: {}",
            $source
        );
    }};
}

#[test]
fn fatal_primitives_report_their_kind() {
    assert_error!(
        r#"@Assert[LessI64[2, 1], "条件不成立"];"#,
        ErrorKind::AssertionFailed { .. }
    );
    assert_error!(r#"@Panic["出大事了"];"#, ErrorKind::Panicked { .. });
    assert_error!(r#"@Todo["尚未实现"];"#, ErrorKind::Unimplemented { .. });
    assert_error!(
        r#"@Unreachable["不该到达"];"#,
        ErrorKind::UnreachableReached { .. }
    );
}

#[test]
fn arithmetic_errors_report_their_kind() {
    assert_error!(
        "@Let[_, AddI64[9223372036854775807, 1]];",
        ErrorKind::IntegerOverflow
    );
    assert_error!(
        "@Let[_, QuotientI64[-9223372036854775808, -1]];",
        ErrorKind::IntegerOverflow
    );
    assert_error!("@Let[_, AddU8[255u8, 1u8]];", ErrorKind::U8Overflow);
    assert_error!("@Let[_, SubU32[0u32, 1u32]];", ErrorKind::U32Overflow);
    assert_error!(
        "@Let[_, AddU64[18446744073709551615u64, 1u64]];",
        ErrorKind::U64Overflow
    );
    assert_error!("@Let[_, NegI32[-2147483648i32]];", ErrorKind::I32Overflow);
    assert_error!(
        "@Let[_, RoundF64[9223372036854775808.0]];",
        ErrorKind::FloatOutOfRange { .. }
    );
    assert_error!(
        "@Let[_, I32ToU32[-1i32]];",
        ErrorKind::IntConversionOutOfRange { .. }
    );
    assert_error!("@Let[_, U32ToChar[1114112u32]];", ErrorKind::InvalidCharScalar);
}

#[test]
fn container_errors_report_their_kind() {
    assert_error!("@Let[_, @ListGet[{1}, 5u64]];", ErrorKind::IndexOutOfRange);
    assert_error!(
        "@Let[empty : List[i64], {}]; @Let[_, @ListHead[empty]];",
        ErrorKind::EmptyListHead
    );
    assert_error!(
        "@Let[_, @ListRiffle[{1, 2}, 0, 0u64]];",
        ErrorKind::InvalidInterval
    );
    assert_error!(
        "@Let[_, @ListWindow[{1, 2}, 0u64]];",
        ErrorKind::InvalidWindowSize
    );
    assert_error!(
        "@Let[_, @ListChunk[{1, 2}, 0u64]];",
        ErrorKind::InvalidChunkSize
    );
    assert_error!(
        "@Let[_, ListRangeI64[0, 5, 0u32]];",
        ErrorKind::InvalidRangeStep
    );
    assert_error!(
        "@Let[_, ListRangeU64[0u64, 5u64, 0u32]];",
        ErrorKind::InvalidRangeStep
    );
    assert_error!(
        "@Let[_, @ListInsert[{1}, 2u64, 2]];",
        ErrorKind::IndexOutOfRange
    );
    assert_error!("@Let[_, @ListRemoveAt[{1}, 1u64]];", ErrorKind::IndexOutOfRange);
    assert_error!("@Let[_, ClampI64[0, 5, 1]];", ErrorKind::InvalidClampRange);
    assert_error!(
        "@Let[_, ClampF64[0.0, SqrtF64[-1.0], 1.0]];",
        ErrorKind::InvalidClampRange
    );
    assert_error!("@Let[_, PowerI64[2, 64u32]];", ErrorKind::IntegerOverflow);
}

#[test]
fn time_errors_report_their_kind() {
    assert_error!(
        "@Let[_, EpochMillisToDateTime[9223372036854775807]];",
        ErrorKind::DateTimeOutOfRange
    );
}

#[test]
fn repl_detached_task_cannot_read_stdin() {
    let program = parse(
        r#"
@Main[
  @Let[task, @Spawn[@Fn[[] : Result[Option[string], StdioError],
    ReadLineFromStdio[Stdin[]]]]],
  @Let[_, @Detach[task]],
  @Let[outcome, @Join[task]],
  @Assert[
    @Match[outcome, {
      (Result/Ok[inner], @Match[inner, {
        (Result/Err[error], @Match[error, {
          (StdioError/Unavailable[], true),
          (_, false)
        }]),
        (_, false)
      }]),
      (_, false)
    }],
    "REPL 中的分离任务不能读标准输入"
  ]
]
"#,
    )
    .expect("脚本应可解析");
    let mut session = Session::new();
    let mut scheduler = Scheduler::new();
    scheduler.set_repl_mode(true);
    let result = run_program(&mut scheduler, &mut session, &program);
    scheduler.shutdown();
    assert!(result.is_ok(), "脚本应正常结束: {result:?}");
}

#[test]
fn repl_detached_child_cannot_read_stdin() {
    let program = parse(
        r#"
@Main[
  @Let[(tx : Sender[Task[Result[Option[string], StdioError]]],
        rx : Receiver[Task[Result[Option[string], StdioError]]]), @Channel[]],
  @Let[parent, @Spawn[@Fn[[] : nil,
    @Block[
      @Let[child, @Spawn[@Fn[[] : Result[Option[string], StdioError],
        ReadLineFromStdio[Stdin[]]]]],
      @Let[_, @Match[@Send[tx, child], {
        (Result/Ok[_], nil),
        (Result/Err[_], nil)
      }]],
      @Let[_, @Join[child]],
      nil
    ]]]],
  @Let[_, @Detach[parent]],
  @Let[child, @Match[@Receive[rx, Option/Some[1000u64]], {
    (Result/Ok[message], @Match[message, {
      (Option/Some[task], task),
      (Option/None[], @Panic["未收到子任务"])
    }]),
    (Result/Err[_error], @Panic["未收到子任务"])
  }]],
  @Assert[
    @Match[@Join[child], {
      (Result/Ok[inner], @Match[inner, {
        (Result/Err[error], @Match[error, {
          (StdioError/Unavailable[], true),
          (_, false)
        }]),
        (_, false)
      }]),
      (_, false)
    }],
    "分离任务的子任务也不能读标准输入"
  ]
]
"#,
    )
    .expect("脚本应可解析");
    let mut session = Session::new();
    let mut scheduler = Scheduler::new();
    scheduler.set_repl_mode(true);
    let result = run_program(&mut scheduler, &mut session, &program);
    scheduler.shutdown();
    assert!(result.is_ok(), "脚本应正常结束: {result:?}");
}

#[test]
fn module_init_rejects_detach_in_functions() {
    assert_error!(
        r"
@Def[detach, [task : Task[nil]] : nil, @Detach[task]];
@Let[task, @Spawn[@Fn[[] : nil, nil]]];
detach[task];
",
        ErrorKind::DetachInModuleInit
    );
}

#[test]
fn scheduler_errors_report_their_kind() {
    assert_error!(
        r"
@Main[
  @Let[(tx : Sender[i64], rx : Receiver[i64]), @Channel[]],
  @Let[worker, @Fn[[] : i64,
    @Match[@Receive[rx, Option/None[]], {
      (Result/Ok[message], @Match[message, {
        (Option/Some[value], value),
        (Option/None[], 0)
      }]),
      (Result/Err[_error], 0)
    }]]],
  @Let[task, @Spawn[worker]],
  @Let[_, @Join[task]],
  @Let[_, tx]
]
",
        ErrorKind::Deadlock
    );
}
