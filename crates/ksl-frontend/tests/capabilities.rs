//! 编译期能力的语言表面过滤.

use ksl_catalog::capability::Capabilities;
use ksl_diagnostics::error::ErrorKind;
use ksl_frontend::check::Session;
use ksl_frontend::testutil::parse;
use ksl_frontend::validate::{self, SourceKind};

#[test]
fn graphics_names_follow_capabilities() {
    let program = parse("@Let[_, Vector2/Vec2[1.0f32, 2.0f32]];").expect("脚本应可解析");
    let mut disabled = Session::new();
    let error = disabled
        .check(&program)
        .expect_err("未启用能力时图形类型应不可见");
    assert!(
        matches!(error.kind(), Some(ErrorKind::UnknownType)),
        "错误种类不符: {error}"
    );

    let mut enabled = Session::with_capabilities(Capabilities::graphics());
    enabled.check(&program).expect("启用图形能力后应可检查");
}

#[test]
fn audio_names_follow_capabilities() {
    let program = parse("@Let[_, IsAudioDeviceReady[]]; @Let[_, AudioError/NotInitialized[]];")
        .expect("脚本应可解析");
    let mut disabled = Session::new();
    disabled
        .check(&program)
        .expect_err("未启用能力时音频名字应不可见");

    let mut enabled = Session::with_capabilities(Capabilities::audio());
    enabled.check(&program).expect("启用音频能力后应可检查");
}

#[test]
fn graphics_forms_follow_capabilities() {
    let source = r#"@Main[@Let[_, @Window[1i32, 1i32, "x", {}, nil]]];"#;
    let program = parse(source).expect("脚本应可解析");
    validate::validate(&program, SourceKind::Module).expect("@Window 位于 @Main");
    let mut disabled = Session::new();
    let error = disabled
        .check(&program)
        .expect_err("未启用图形能力时 @Window 应不可用");
    assert!(
        matches!(error.kind(), Some(ErrorKind::CapabilityDisabled)),
        "错误种类不符: {error}"
    );

    let mut enabled = Session::with_capabilities(Capabilities::graphics());
    enabled
        .check(&program)
        .expect("启用图形能力后 @Window 应可检查");
}

#[test]
fn disabled_capability_type_names_can_be_declared() {
    let source = "@Data[Vector2, {V[f32, f32]}]; @Let[_, Vector2/V[1.0f32, 2.0f32]];";
    let program = parse(source).expect("脚本应可解析");
    let mut disabled = Session::new();
    disabled
        .check(&program)
        .expect("未启用能力时图形类型名可由用户声明");

    let mut enabled = Session::with_capabilities(Capabilities::graphics());
    let error = enabled
        .check(&program)
        .expect_err("启用能力后图形类型名应被保留");
    assert!(matches!(error.kind(), Some(ErrorKind::ReservedName)));
}
