//! 调度公平性: 长基本块必须让出给就绪任务.

use ksl_value::value::Value;

use super::run_with;
use crate::runtime::scheduler::Scheduler;

#[test]
fn instruction_budget_lets_ready_task_run() {
    let items = (0..100).map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
    let source = r#"
@Main[
  @Let[(tx : Sender[i64], rx : Receiver[i64]), @Channel[]],
  @Let[worker, @Fn[[] : Result[nil, ChannelError], @Send[tx, 1]]],
  @Let[_, @Spawn[worker]],
  @Let[_, {ITEMS}],
  @Assert[
    @Match[@Receive[rx, Option/Some[1000u64]], {
      (Result/Ok[message], @IsSome[message]),
      (Result/Err[_e], false)
    }],
    "长基本块应让出给就绪任务"
  ]
]
"#
    .replace("ITEMS", &items);
    let mut scheduler = Scheduler::new();
    scheduler.set_slice_budget(20);
    let result = run_with(&mut scheduler, &source);
    assert!(matches!(result, Ok(Value::Nil)), "程序应正常结束: {result:?}");
    scheduler.shutdown();
}
