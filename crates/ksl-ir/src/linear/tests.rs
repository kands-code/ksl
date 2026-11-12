//! 线性 IR 模块测试.

use std::fmt::Write as _;

use super::*;

fn linear(source: &str) -> String {
    let program = ksl_frontend::testutil::parse(source).expect("脚本应可解析");
    let mut session = ksl_frontend::check::Session::new();
    let typed = session.check_typed(&program, None).expect("脚本应通过类型检查");
    let module = crate::lower::to_cps(&typed);
    linearize(&module).to_string()
}

#[test]
fn tail_call_and_return_are_terminators() {
    let ir = linear(
        r"
@Def[count, [n : i64] : i64,
    @If[LessOrEqualI64[n, 0], 0, count[SubI64[n, 1]]]];
count[3]
",
    );
    assert!(ir.contains("fn count("));
    assert!(ir.contains("if "));
    assert!(ir.contains("tailcall "));
    assert!(ir.contains("return "));
    assert!(ir.contains("free [count]"), "递归函数应捕获自身: {ir}");
}

#[test]
fn call_result_uses_a_target_block() {
    let ir = linear(
        r"
@Def[addOne, [n : i64] : i64, AddI64[n, 1]];
@Let[x, addOne[2]];
x
",
    );
    assert!(ir.contains("call addOne"), "缺少调用: {ir}");
    assert!(ir.contains(" -> b"), "缺少目标块: {ir}");
}

#[test]
fn match_and_continuation_blocks_are_explicit() {
    let ir = linear(
        r"
@Let[x, @Match[Option/Some[1], {
    (/Some[n], n),
    (/None[], 0)
}]];
x
",
    );
    assert!(ir.contains("match "));
    assert!(ir.contains("jump b"));
    // 模式绑定成为目标块参数, 运行时没有续延表.
    assert!(ir.contains("Some[n : i64] -> b"), "模式参数缺失: {ir}");
}

#[test]
fn closure_captures_only_free_variables() {
    let ir = linear(
        r"
@Let[x, 10];
@Let[f, @Fn[[y : i64] : i64, AddI64[x, y]]];
@Let[g, @Fn[[] : i64, AddI64[1, 2]]];
AddI64[f[5], g[]]
",
    );
    assert!(ir.contains("free [x]"), "匿名函数应只捕获 x: {ir}");
    assert!(!ir.contains("free [x, y]"), "形参不应进入捕获: {ir}");
    assert!(!ir.contains("free [AddI64]"), "内置函数不应进入捕获: {ir}");
}

#[test]
fn synchronous_builtin_calls_become_instructions() {
    let bound = linear(
        r"
@Def[f, [n : i64] : i64, @Block[
  @Let[x, AddI64[n, 1]],
  x
]];
f[1]
",
    );
    assert!(
        bound.contains("let x#1 = @AddI64"),
        "绑定位置的同步内置调用应成为指令: {bound}"
    );
    assert!(
        !bound.contains("call @AddI64"),
        "绑定位置不应保留调用终止指令: {bound}"
    );

    let tail = linear(
        r"
@Def[inc, [n : i64] : i64, AddI64[n, 1]];
inc[1]
",
    );
    assert!(tail.contains("= @AddI64"), "尾位置的同步求值应成为指令: {tail}");
    assert!(!tail.contains("call @AddI64"), "尾位置不应保留调用: {tail}");
}

#[test]
fn effectful_builtins_become_instructions() {
    let ir = linear(
        r#"
@Def[f, [x : i64] : i64, @Block[
  @Let[_, Print["x"]],
  AddI64[x, 1]
]];
f[1]
"#,
    );
    assert!(ir.contains("= @Print"), "写出应成为指令: {ir}");
    assert!(!ir.contains("call @Print"), "写出不应保留调用: {ir}");
}

#[test]
fn io_builtins_keep_their_continuation() {
    let ir = linear(
        r"
@Def[f, [] : Result[Option[string], StdioError],
  ReadLineFromStdio[Stdin[]]
];
f[]
",
    );
    assert!(ir.contains("call @ReadLineFromStdio"), "输入应保留续延: {ir}");
    assert!(!ir.contains("= @ReadLineFromStdio"), "输入不应成为指令: {ir}");
}

#[test]
fn synchronous_primitives_become_instructions() {
    let ir = linear(
        r"
@Def[f, [d : Dict[i64, i64], k : i64] : i64, @Block[
  @Let[x, @DictGet[d, k, 0]],
  @Let[_, @DictGet[d, k, DivideI64[1, 0]]],
  x
]];
f[@Dict[], 0]
",
    );
    assert!(
        ir.contains("= prim @DictGet"),
        "原子 default 应直接成为原语: {ir}"
    );
    assert!(
        ir.contains("= prim @DictLookup"),
        "非原子 default 仍应使用查找原语: {ir}"
    );
}

#[test]
fn asynchronous_primitives_keep_their_continuation() {
    let ir = linear(
        r"
@Def[f, [xs : List[i64]] : List[i64],
  @ListMap[xs, @Fn[[x : i64] : i64, AddI64[x, 1]]]
];
f[{1}]
",
    );
    assert!(!ir.contains("= prim @ListMap"), "高阶原语不应成为指令: {ir}");
    assert!(ir.contains("prim @ListMap"), "高阶原语应保留: {ir}");
}

#[test]
fn long_list_linearizes_without_call_stack() {
    let items = (0..2000).map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
    let ir = linear(&format!("@Let[xs, {{{items}}}]; xs"));
    assert!(ir.contains("fn $main("), "长列表应完成线性化");
}

#[test]
fn long_statement_sequence_linearizes_without_call_stack() {
    let mut source = String::new();
    for i in 0..2000 {
        writeln!(source, "@Let[x{i}, AddI64[{i}, 0]];").expect("写入字符串应成功");
    }
    source.push_str("x1999");
    let ir = linear(&source);
    assert!(ir.contains("fn $main("), "长语句序列应完成线性化");
}

#[test]
fn dead_slots_are_emitted_once_per_block() {
    // 每个槽位只在最后使用后的第一个原语清理一次, 后续原语不重复列出.
    let source = r"
@Def[f, [d : Dict[i64, i64], k : i64] : bool, @Block[
  @Let[d2, @DictRemove[d, k]],
  @DictHas[d2, k]
]];
f[@Dict[], 0]
";
    let program = ksl_frontend::testutil::parse(source).expect("脚本应可解析");
    let mut session = ksl_frontend::check::Session::new();
    let typed = session.check_typed(&program, None).expect("脚本应通过类型检查");
    let module = linearize(&crate::lower::to_cps(&typed));
    let function = module
        .functions
        .iter()
        .find(|function| function.name.as_str() == "f")
        .expect("函数 f 应存在");
    let mut prims = 0;
    for block in &function.blocks {
        let mut seen = std::collections::HashSet::new();
        for instr in &block.instrs {
            let Instr::Prim { dead, .. } = instr else {
                continue;
            };
            prims += 1;
            for slot in dead {
                assert!(seen.insert(*slot), "槽位 {slot} 在同一块内重复清理");
            }
        }
    }
    assert!(prims >= 2, "测试应覆盖至少两个同步原语");
}

#[test]
fn scalar_binary_is_specialized() {
    let source = r"
@Def[sum, [x : i64, y : i64] : i64, AddI64[x, y]];
sum[1, 2]
";
    let program = ksl_frontend::testutil::parse(source).expect("脚本应可解析");
    let mut session = ksl_frontend::check::Session::new();
    let typed = session.check_typed(&program, None).expect("脚本应通过类型检查");
    let module = linearize(&crate::lower::to_cps(&typed));
    let specialized = module.functions.iter().any(|function| {
        function
            .blocks
            .iter()
            .flat_map(|block| &block.instrs)
            .any(|instr| {
                matches!(
                    instr,
                    Instr::Scalar {
                        ty: ScalarType::I64,
                        op: ScalarArith::Add,
                        ..
                    }
                )
            })
    });
    assert!(specialized, "AddI64 应特化为标量指令");
}

#[test]
fn unsupported_builtin_stays_generic() {
    let source = r"
@Def[neg, [x : i64] : i64, NegI64[x]];
neg[1]
";
    let program = ksl_frontend::testutil::parse(source).expect("脚本应可解析");
    let mut session = ksl_frontend::check::Session::new();
    let typed = session.check_typed(&program, None).expect("脚本应通过类型检查");
    let module = linearize(&crate::lower::to_cps(&typed));
    let generic = module.functions.iter().any(|function| {
        function
            .blocks
            .iter()
            .flat_map(|block| &block.instrs)
            .any(|instr| {
                matches!(
                    instr,
                    Instr::Builtin { callee, .. }
                        if *callee == ksl_catalog::builtin::BuiltinId::NegI64
                )
            })
    });
    assert!(generic, "NegI64 应保留为内置调用");
}
