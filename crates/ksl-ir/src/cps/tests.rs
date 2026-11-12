//! CPS IR 模块测试.

fn lower(source: &str) -> String {
    let program = ksl_frontend::testutil::parse(source).expect("脚本应可解析");
    let mut session = ksl_frontend::check::Session::new();
    let typed = session.check_typed(&program, None).expect("脚本应通过类型检查");
    crate::lower::to_cps(&typed).to_string()
}

#[test]
fn tail_and_non_tail_calls_are_distinct() {
    let ir = lower(
        r"
@Def[count, [n : i64] : i64,
  @If[LessOrEqualI64[n, 0], 0, count[SubI64[n, 1]]]];
@Def[sum, [n : i64] : i64,
  @If[LessOrEqualI64[n, 0], 0, AddI64[1, sum[SubI64[n, 1]]]]];
count[10]
",
    );
    assert!(ir.contains("tailcall count("));
    assert!(ir.contains("call sum("));
}

#[test]
fn task_and_channel_primitives_are_explicit() {
    let ir = lower(
        r"
@Let[(tx : Sender[i64], rx : Receiver[i64]), @Channel[]];
@Let[worker, @Fn[[] : i64,
  @Match[@Receive[rx, Option/None[]], {
    (Result/Ok[message], @Match[message, {
      (Option/Some[value], value),
      (Option/None[], 0)
    }]),
    (Result/Err[_e], 0)
  }]]];
@Let[task, @Spawn[worker]];
@Let[_, @Send[tx, 1]];
@Let[_, @Join[task]];
nil
",
    );
    assert!(ir.contains("fn $fn"), "缺少任务函数: {ir}");
    assert!(ir.contains("prim @SpawnTask("));
    assert!(ir.contains("prim @ReceiveChannel("));
    assert!(ir.contains("prim @SendChannel("));
    assert!(ir.contains("prim @Join("));
}

#[test]
fn receive_timeout_uses_u64_option() {
    let ir = lower(
        r"
@Let[(tx : Sender[i64], rx : Receiver[i64]), @Channel[]];
@Let[_, @Receive[rx, Option/None[]]];
nil
",
    );
    assert!(
        ir.contains(": Option[u64] = Option/None[]"),
        "超时绑定应为 Option[u64]: {ir}"
    );
    assert!(
        !ir.contains(": Option[i64] = Option/None[]"),
        "超时绑定不应写成 Option[i64]: {ir}"
    );
}

#[test]
fn data_declarations_and_constructors_lower_to_cps() {
    let ir = lower(
        r"
@Data[Shape, {Circle[f64], Point[]}];
@Let[shapes, {Shape/Circle[1.0]}];
shapes
",
    );
    assert!(ir.contains("data Shape {"));
    assert!(ir.contains("Circle[f64]"));
    assert!(ir.contains("Shape/Circle["));
}

#[test]
fn list_operations_lower_to_primitives() {
    let ir = lower(
        r#"
@Data[Shape, {Circle[f64], Point[]}];
@Let[shapes, {Shape/Circle[1.0]}];
@ListMap[shapes, @Fn[[shape : Shape] : string, "ok"]]
"#,
    );
    assert!(ir.contains("prim @ListMap("));
}

#[test]
fn long_list_formats_without_recursion() {
    // CPS 文本输出不按树深递归; 用长列表覆盖显式栈格式化路径.
    let items = (0..5000).map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
    let ir = lower(&format!("@Let[xs, {{{items}}}]; xs"));
    assert!(ir.contains("global let xs"), "长列表应完成 CPS 格式化");
}
