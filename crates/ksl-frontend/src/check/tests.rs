//! 类型检查内部状态测试.
//!
//! 类型别名与模块上下文在 ksl 源码层面不可见.

use ksl_base::name::Name;
use ksl_base::source::Span;

use super::*;

#[test]
fn aliases_follow_introduction_position() {
    let full = Name::new("lib/a/A");
    let mut bindings = TypeBindings::new();
    bindings.insert(
        Name::new("Later"),
        TypeBinding::new(
            TypeTarget::Data(full.clone()),
            Span {
                start: 20,
                end: 25,
                ..Span::default()
            },
        ),
    );
    bindings.insert(
        Name::new("Earlier"),
        TypeBinding::new(
            TypeTarget::Data(full.clone()),
            Span {
                start: 5,
                end: 10,
                ..Span::default()
            },
        ),
    );

    let ty = Type::data(full.clone());
    assert_eq!(display_type(&ty, &bindings), "Earlier");
    assert_eq!(bindings.type_names().resolve(&full), Name::new("Earlier"));
}

#[test]
fn merge_rejects_conflicting_type_binding() {
    let name = Name::new("Widget");
    let first_full = Name::new("first/Widget");
    let second_full = Name::new("second/Widget");
    let mut first = ModuleContext::default();
    first.type_env.bind(
        name.clone(),
        TypeTarget::Opaque(first_full.clone()),
        Span::default(),
    );
    let mut second = ModuleContext::default();
    second.type_env.bind(
        name.clone(),
        TypeTarget::Opaque(second_full.clone()),
        Span::default(),
    );

    let mut session = Session::new();
    session.merge_module_context(first).expect("首次合并应成功");
    let error = session
        .merge_module_context(second)
        .expect_err("同名不同类型应被拒绝");
    assert!(matches!(
        error.kind(),
        Some(ksl_diagnostics::error::ErrorKind::DuplicateImport { .. })
    ));
    assert_eq!(
        session.type_env().resolve(&name),
        Some(TypeTarget::Opaque(first_full.clone())),
        "冲突时不应修改已有绑定"
    );
}

#[test]
fn imported_opaque_type_remains_usable() {
    let widget = Name::new("Widget");
    let full = Name::new("demo/Widget");
    let mut context = ModuleContext::default();
    context
        .type_env
        .bind(widget, TypeTarget::Opaque(full), Span::default());

    let mut session = Session::new();
    session.merge_module_context(context).expect("合并应成功");
    let program =
        crate::testutil::parse("@Let[w : Widget, @Panic[\"x\"]];").expect("脚本应可解析");
    session.check(&program).expect("导入的不透明类型应可解析");
}

#[test]
fn with_raw_mode_checks_body_against_result_ok_type() {
    let program = crate::testutil::parse(
        "@Let[result : Result[i64, StdioError], @WithRawMode[Stdin[], 7i64]];",
    )
    .expect("脚本应可解析");
    Session::new()
        .check(&program)
        .expect("WithRawMode 应按 Result 的期望检查 body");
}
