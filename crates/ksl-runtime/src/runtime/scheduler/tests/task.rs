//! 任务生命周期与错误上报.

use ksl_diagnostics::error::RuntimeError as Error;
use ksl_value::value::Value;

use super::run_with;
use crate::runtime::scheduler::Scheduler;

#[test]
fn task_shares_command_line_args() {
    let source = r#"
@Main[
  @Let[w, @Fn[[] : u64, @ListLength[Args[]]]],
  @Let[p, @Spawn[w]],
  @Let[v, @Match[@Join[p], { (Result/Ok[v], v), (Result/Err[_e], 0u64) }]],
  @Assert[EqualU64[v, 2u64], "Args 在任务内可见"]
]
"#;
    let mut scheduler = Scheduler::new();
    scheduler.set_args(vec!["a".to_string(), "b".to_string()]);
    let result = run_with(&mut scheduler, source);
    scheduler.shutdown();
    assert!(matches!(result, Ok(Value::Nil)), "程序应正常结束: {result:?}");
}

#[test]
fn channel_timers_deliver_and_cancel() {
    let source = r#"
@Main[
  @Let[(tx : Sender[i64], rx : Receiver[i64]), @Channel[]],
  @Let[timer, @SetTimer[tx, 7, 10u64]],
  @Let[id, @Match[timer, {
    (Option/Some[id], id),
    (Option/None[], 0u64)
  }]],
  @Assert[GreaterU64[id, 0u64], "定时器应登记成功"],
  @Assert[@CancelTimer[id], "定时器应可取消"],
  @Assert[
    @Match[@Receive[rx, Option/Some[50u64]], {
      (Result/Ok[message], @Match[message, {
        (Option/Some[_], false),
        (Option/None[], true)
      }]),
      (Result/Err[_e], true)
    }],
    "取消后不应投递消息"
  ]
]
"#;
    let mut scheduler = Scheduler::new();
    let result = run_with(&mut scheduler, source);
    assert!(matches!(result, Ok(Value::Nil)), "程序应正常结束: {result:?}");
    assert!(
        scheduler.coordinator.send_timers.is_empty(),
        "取消后不应保留定时器"
    );
    scheduler.shutdown();
}

#[test]
fn deep_task_tree_completes() {
    let source = r#"
@Def[chain, [depth : i64] : nil,
  @If[GreaterI64[depth, 0],
    @Block[
      @Let[child, @Spawn[@Fn[[] : nil, chain[SubI64[depth, 1]]]]],
      @Let[_, @Join[child]],
      nil
    ],
    nil]];

@Main[
  @Let[root, @Spawn[@Fn[[] : nil, chain[20000]]]],
  @Let[_, @Match[@Join[root], {
    (Result/Ok[_v], nil),
    (Result/Err[_e], @Panic["深层任务应正常结束"])
  }]]
]
"#;
    let mut scheduler = Scheduler::new();
    let result = run_with(&mut scheduler, source);
    scheduler.shutdown();
    assert!(matches!(result, Ok(Value::Nil)), "程序应正常结束: {result:?}");
}

#[test]
fn task_failures_are_reported_only_when_unobserved() {
    let source = r#"
@Main[
  @Let[bad, @Fn[[] : i64, DivideI64[1, 0]]],
  @Let[sleeper, @Fn[[] : i64, @Block[@Sleep[10u64], 0]]],
  @Let[_, @Spawn[bad]],
  @Let[s, @Spawn[sleeper]],
  @Let[v, @Match[@Join[s], { (Result/Ok[v], v), (Result/Err[_e], -1) }]],
  @Assert[EqualI64[v, 0], "未观察的任务失败不影响主流程"],
  @Let[_, @Join[@Spawn[bad]]]
]
"#;
    let mut scheduler = Scheduler::new();
    let result = run_with(&mut scheduler, source);
    assert!(matches!(result, Ok(Value::Nil)));

    let errors = scheduler.take_task_errors();
    assert_eq!(errors.len(), 1);
    assert!(matches!(
        &errors[0],
        Error::Runtime(error)
            if matches!(error.kind(), Some(ksl_diagnostics::error::ErrorKind::DivisionByZero))
    ));
    assert!(scheduler.take_task_errors().is_empty());
    scheduler.shutdown();
}

#[test]
fn cancelled_join_failure_is_reported() {
    let errors = run_errors(
        r"
@Main[
  @Let[bad, @Fn[[] : i64, @Block[@Sleep[50u64], DivideI64[1, 0]]]],
  @Let[b, @Spawn[bad]],
  @Let[joiner, @Fn[[] : i64, @Match[@Join[b], {
    (Result/Ok[v], v),
    (Result/Err[_e], -1)
  }]]],
  @Let[j, @Spawn[joiner]],
  @Let[_, @Sleep[20u64]],
  @Let[_, @Cancel[j]],
  @Let[_, @Sleep[80u64]],
  nil
]
",
    );
    assert_eq!(errors.len(), 1, "Join 等待者终止后失败应作为未观察错误报告");
    assert!(matches!(
        &errors[0],
        Error::Runtime(error)
            if matches!(error.kind(), Some(ksl_diagnostics::error::ErrorKind::DivisionByZero))
    ));
}

fn run_errors(source: &str) -> Vec<Error> {
    let mut scheduler = Scheduler::new();
    let result = run_with(&mut scheduler, source);
    assert!(matches!(result, Ok(Value::Nil)), "脚本应正常结束: {result:?}");
    let errors = scheduler.take_task_errors();
    scheduler.shutdown();
    errors
}

#[test]
fn execution_scope_cleanup_handles_timers() {
    let source = r"
@Let[(tx : Sender[i64], rx : Receiver[i64]), @Channel[]];
@Let[timer, @SetTimer[tx, 1, 60000u64]];
@Let[_, timer];
nil
";

    let mut failed = Scheduler::new();
    failed.begin_execution_scope();
    let result = run_with(&mut failed, source);
    assert!(matches!(result, Ok(Value::Nil)), "脚本应正常结束: {result:?}");
    assert!(
        !failed.coordinator.send_timers.is_empty(),
        "成功登记的定时器应留在协调器"
    );
    failed.finish_execution(false);
    assert!(
        failed.coordinator.send_timers.is_empty(),
        "失败执行应清理定时器"
    );
    failed.shutdown();

    let mut succeeded = Scheduler::new();
    succeeded.begin_execution_scope();
    let result = run_with(&mut succeeded, source);
    assert!(matches!(result, Ok(Value::Nil)), "脚本应正常结束: {result:?}");
    succeeded.finish_execution(true);
    assert!(
        !succeeded.coordinator.send_timers.is_empty(),
        "成功执行不清理定时器"
    );
    succeeded.shutdown();
}

#[test]
fn failed_execution_scope_cancels_tasks() {
    let mut scheduler = Scheduler::new();
    scheduler.begin_execution_scope();
    let result = run_with(
        &mut scheduler,
        r"
@Main[
  @Let[task, @Spawn[@Fn[[] : i64, @Block[@Sleep[60000u64], 1]]]],
  @Let[_, @Detach[task]],
  nil
]
",
    );
    assert!(matches!(result, Ok(Value::Nil)), "脚本应正常结束: {result:?}");
    assert!(scheduler.coordinator.task_count() > 0, "分离任务应仍在等待");
    scheduler.finish_execution(false);
    assert_eq!(scheduler.coordinator.task_count(), 0, "失败执行应终止任务");
    scheduler.shutdown();
}
