//! 类型检查的正向结果.
//!
//! 这里断言推断出的具体类型; 运行时行为由脚本测试覆盖.

use ksl_base::name::Name;
use ksl_base::types::Type;
use ksl_frontend::check::Session;
use ksl_frontend::testutil::parse;

fn bindings(source: &str) -> Vec<(Name, Type)> {
    let program = parse(source).expect("脚本应可解析");
    let mut session = Session::new();
    session.check(&program).expect("脚本应通过类型检查");
    session.bindings()
}

fn binding_type(source: &str, name: &str) -> Type {
    bindings(source)
        .into_iter()
        .find_map(|(binding, ty)| (binding.as_str() == name).then_some(ty))
        .unwrap_or_else(|| panic!("绑定 {name} 不存在"))
}

#[expect(clippy::needless_pass_by_value)]
fn assert_binding(source: &str, name: &str, expected: Type) {
    assert_eq!(binding_type(source, name), expected, "绑定 {name} 类型不符");
}

#[test]
fn annotations_and_context_fix_literal_types() {
    let source = r"
@Let[x8 : u8, 12u8];
@Let[xs : List[u8], {1u8, 2u8}];
@Let[empty : List[i64], {}];
@Let[pair : Pair[u8, i64], (255u8, 256)];
@Let[first, @ListGet[{1, 2}, 0u64]];
";
    assert_binding(source, "x8", Type::U8);
    assert_binding(source, "xs", Type::list(Type::U8));
    assert_binding(source, "empty", Type::list(Type::I64));
    assert_binding(source, "pair", Type::pair(Type::U8, Type::I64));
    assert_binding(source, "first", Type::I64);
}

#[test]
fn if_branches_unify_options_and_empty_containers() {
    let source = r"
@Let[flag, true];
@Let[some_first, @If[flag, Option/Some[1], Option/None[]]];
@Let[none_first, @If[flag, Option/None[], Option/Some[1]]];
@Let[empty_branch, @If[flag, {}, {1}]];
@Let[some_none, {Option/None[], Option/Some[1]}];
@Let[set_first, @If[flag, @Set[], @Set[1]]];
@Let[set_second, @If[flag, @Set[1], @Set[]]];
";
    let option = Type::option(Type::I64);
    assert_binding(source, "some_first", option.clone());
    assert_binding(source, "none_first", option.clone());
    assert_binding(source, "empty_branch", Type::list(Type::I64));
    assert_binding(source, "some_none", Type::list(option));
    assert_binding(source, "set_first", Type::set(Type::I64));
    assert_binding(source, "set_second", Type::set(Type::I64));
}

#[test]
fn empty_containers_take_expected_types() {
    let source = r"
@Let[dict_expected : Dict[string, i64], @DictFromEntries[{}]];
@Let[set_expected : Set[i64], @SetFromList[{}]];
@Let[entry_expected : List[Pair[string, i64]], @DictEntries[@Dict[]]];
@Let[item_expected : List[i64], @SetItems[@Set[]]];
";
    assert_binding(source, "dict_expected", Type::dict(Type::Str, Type::I64));
    assert_binding(source, "set_expected", Type::set(Type::I64));
    assert_binding(
        source,
        "entry_expected",
        Type::list(Type::pair(Type::Str, Type::I64)),
    );
    assert_binding(source, "item_expected", Type::list(Type::I64));
}

#[test]
fn higher_order_container_operations_fix_result_types() {
    let source = r#"
@Let[to_text : Fn[[i64] : string], @Fn[[n : i64] : string, "x"]];
@Let[mapped, @ListMap[{1, 2}, to_text]];
@Let[fold : Fn[[i64, i64] : i64], @Fn[[a : i64, b : i64] : i64, a]];
@Let[folded, @ListFold[{1, 2}, fold, 0]];
@Let[left, @Fst[(1, 'a')]];
"#;
    assert_binding(source, "mapped", Type::list(Type::Str));
    assert_binding(source, "folded", Type::I64);
    assert_binding(source, "left", Type::I64);
}

#[test]
fn builtin_container_operations_keep_element_types() {
    let source = r"
@Let[d, @Dict[(1i32, 2i32)]];
@Let[dict_value, @DictGet[d, 1i32, 0i32]];
@Let[xs, {1i32, 2i32}];
@Let[length, @ListLength[xs]];
";
    assert_binding(source, "d", Type::dict(Type::I32, Type::I32));
    assert_binding(source, "dict_value", Type::I32);
    assert_binding(source, "xs", Type::list(Type::I32));
    assert_binding(source, "length", Type::U64);
}

#[test]
fn builtin_constructors_accept_task_and_channel_signatures() {
    let source = r#"
@Def[take_task, [t : Task[i64]] : nil, nil];
@Def[take_sender, [s : Sender[string]] : nil, nil];
@Def[take_receiver, [r : Receiver[string]] : nil, nil];
@Def[exit_message, [e : ExitReason] : string,
  @Match[e, {
    (ExitReason/Cancelled[], "cancelled"),
    (ExitReason/Failed[message], message)
  }]];

@Let[cancelled, ExitReason/Cancelled[]];
@Let[key, KeyEvent/Char['a']];
@Let[stdio_error, StdioError/NotATerminal[]];
@Let[channel_error, ChannelError/Closed[]];
"#;
    assert_binding(source, "cancelled", Type::data(Name::new("ExitReason")));
    assert_binding(source, "key", Type::data(Name::new("KeyEvent")));
    assert_binding(source, "stdio_error", Type::data(Name::new("StdioError")));
    assert_binding(source, "channel_error", Type::data(Name::new("ChannelError")));
}
