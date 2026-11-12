//! `runtime::gc` 模块测试.

use std::sync::Arc;

use ksl_diagnostics::error::RuntimeError;
use ksl_frontend::check::Session;
use ksl_value::value::Value;

use crate::runtime::scheduler::Scheduler;

fn checked(source: &str) -> ksl_frontend::ast::Program {
    crate::testutil::parse(source).expect("脚本应可解析")
}

fn run(session: &mut Session, scheduler: &mut Scheduler, source: &str) -> Value {
    let program = checked(source);
    crate::testutil::run_program(scheduler, session, &program).expect("脚本应可运行")
}

#[test]
fn reachable_recursive_closure_survives_collection() {
    let mut session = Session::new();
    let mut scheduler = Scheduler::new();

    let value = run(
        &mut session,
        &mut scheduler,
        r"
@Def[count, [n : i64] : i64,
  @If[EqualI64[n, 0], 0, count[SubI64[n, 1]]]];
count
",
    );
    let Value::Closure(closure) = &value else {
        panic!("结果应为闭包");
    };
    let reachable = Arc::downgrade(closure);
    drop(value);

    scheduler.collect_cycles(&[]);
    assert!(reachable.upgrade().is_some(), "全局递归函数不应被回收");
    assert!(matches!(
        run(&mut session, &mut scheduler, "count[3]"),
        Value::I64(0)
    ));
    scheduler.shutdown();
}

#[test]
fn unreachable_recursive_closure_is_collected() {
    let mut session = Session::new();
    let mut scheduler = Scheduler::new();

    let value = run(
        &mut session,
        &mut scheduler,
        r"
@Def[unused, [n : i64] : i64,
  @If[EqualI64[n, 0], 0, unused[SubI64[n, 1]]]];
unused
",
    );
    let Value::Closure(closure) = &value else {
        panic!("结果应为闭包");
    };
    let unreachable = Arc::downgrade(closure);
    drop(value);
    run(
        &mut session,
        &mut scheduler,
        r"
@Def[unused, [n : i64] : i64, n];
nil
",
    );
    scheduler.collect_cycles(&[]);

    assert!(unreachable.upgrade().is_none(), "不可达递归闭包应被回收");
    scheduler.shutdown();
}

#[test]
fn rollback_snapshot_values_survive_automatic_collection() {
    let mut session = Session::new();
    let mut scheduler = Scheduler::new();

    let value = run(
        &mut session,
        &mut scheduler,
        r"
@Def[f, [n : i64] : i64,
  @If[EqualI64[n, 0], 0, f[SubI64[n, 1]]]];
f
",
    );
    let Value::Closure(closure) = &value else {
        panic!("结果应为闭包");
    };
    let weak = Arc::downgrade(closure);
    drop(value);

    // 低阈值使执行中途触发收集; 先替换全局 f, 再用长递归跨过预算边界.
    scheduler.set_gc_threshold(1);
    let before = scheduler.collection_count();
    let program = checked(
        r"
@Def[f, [n : i64] : i64,
  @If[EqualI64[n, 0], 0, f[SubI64[n, 1]]]];
@Let[_, f[2000]];
DivideI64[1, 0]
",
    );
    let error = crate::testutil::run_program(&mut scheduler, &mut session, &program)
        .expect_err("除零应产生运行时错误");
    assert!(matches!(error, RuntimeError::Runtime(_)));
    assert!(
        scheduler.collection_count() >= before + 2,
        "执行中途应至少发生一次自动收集"
    );

    // 回滚后的旧闭包环境必须完整, 递归调用应继续可用.
    let result = run(&mut session, &mut scheduler, "f[3]");
    assert!(matches!(result, Value::I64(0)));
    assert!(weak.upgrade().is_some(), "全局与快照中的旧闭包不应被回收");
    scheduler.shutdown();
}

#[test]
fn suspended_task_survives_collection() {
    let mut session = Session::new();
    let mut scheduler = Scheduler::new();

    let worker = run(
        &mut session,
        &mut scheduler,
        r"
@Let[(tx : Sender[i64], rx : Receiver[i64]), @Channel[]];
@Let[worker, @Spawn[@Fn[[] : i64,
  @Match[@Receive[rx, Option/None[]], {
    (Result/Ok[message], @Match[message, {
      (Option/Some[value], value),
      (Option/None[], 0)
    }]),
    (Result/Err[_error], 0)
  }]]]];
worker
",
    );
    assert!(matches!(worker, Value::Task(_)));

    scheduler.collect_cycles(std::slice::from_ref(&worker));

    let result = run(
        &mut session,
        &mut scheduler,
        r"
@Let[_, @Send[tx, 5]];
@Match[@Join[worker], {
  (Result/Ok[value], value),
  (Result/Err[_reason], 0)
}]
",
    );
    assert!(matches!(result, Value::I64(5)), "挂起任务应继续正常工作");
    scheduler.shutdown();
}

#[test]
fn shared_containers_are_marked_once() {
    use ksl_value::value::{Key, List};

    let mut shared = Value::List(Arc::new(List::from_values([Value::I64(1)])));
    for _ in 0..8 {
        shared = Value::List(Arc::new(List::from_values([shared.clone(), shared])));
    }
    let dict: imbl::OrdMap<Key, Value> = [(Key::I64(1), Value::I64(2))].into_iter().collect();
    let dict = Value::Dict(Arc::new(dict));

    let mut marker = super::Marker::new();
    marker.mark_value(&shared);
    marker.mark_value(&dict);
    marker.run();

    // 9 个 List 与 1 个 Dict 各自只展开一次.
    assert_eq!(marker.objects.len(), 10);
}

#[test]
fn receive_retry_keeps_channel_and_messages() {
    let mut session = Session::new();
    let mut scheduler = Scheduler::new();
    scheduler.set_gc_threshold(1);
    let value = run(
        &mut session,
        &mut scheduler,
        r"
@Def[makeAdder, [bias : i64] : Fn[[i64] : i64],
  @Fn[[x : i64] : i64, AddI64[x, bias]]];

@Def[roundtrip, [] : i64,
  @Block[
    @Let[(tx : Sender[Fn[[i64] : i64]], rx : Receiver[Fn[[i64] : i64]]), @Channel[]],
    @Let[_, @Spawn[@Fn[[] : nil,
      @Block[
        @Let[adder, makeAdder[100]],
        @Let[_, @Match[@Send[tx, adder], {
          (Result/Ok[_], nil),
          (Result/Err[_], nil)
        }]],
        nil
      ]]]],
    @Match[@Receive[rx, Option/Some[200u64]], {
      (Result/Ok[message], @Match[message, {
        (Option/Some[function], function[5]),
        (Option/None[], -1)
      }]),
      (Result/Err[_error], -2)
    }]
  ]];

roundtrip[]
",
    );
    assert!(matches!(value, Value::I64(105)));
    scheduler.shutdown();
}
