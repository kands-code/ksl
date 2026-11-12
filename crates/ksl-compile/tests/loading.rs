//! 模块加载: 依赖图, 路径, 声明与入口归一化.

use ksl_base::source::Sources;
use ksl_base::testutil::{write, write_path};
use ksl_compile::{CachedImports, CompileCache, ModuleId, RootSource, load};
use ksl_diagnostics::error::ErrorKind;

mod common;
use common::*;

#[test]
fn loads_dependencies_in_postorder() {
    let graph = load_unlinked(
        "order",
        &[
            ("lib/a.ksl", r#"@Use[{B}, "b"]; @Data[A, {X[]}]; @Export[^A];"#),
            ("lib/b.ksl", r"@Data[B, {Y[]}]; @Export[^B];"),
        ],
        r#"@Use[{A}, "lib/a"]; @Use[{B}, "lib/b"];"#,
    );
    let order: Vec<&str> = graph.order().iter().map(ModuleId::as_str).collect();
    assert_eq!(order, ["lib/b", "lib/a", "main"]);
    assert_eq!(graph.root().as_str(), "main");
    assert!(graph.get(&ModuleId::new("lib/a".to_string())).is_some());
}

#[test]
fn deep_dependency_chain_loads() {
    const DEPTH: usize = 2000;
    let root = temp_root("deep_chain");
    let mut main = None;
    for i in 0..DEPTH {
        let text = if i + 1 < DEPTH {
            format!("@Export[v]; @Let[v, nil]; @Use[{{(v, next)}}, \"m{}\"];", i + 1)
        } else {
            "@Export[v]; @Let[v, nil];".to_string()
        };
        if i == 0 {
            main = Some(write_path(&root, "m0.ksl", &text));
        } else {
            write(&root, &format!("m{i}.ksl"), &text);
        }
    }
    let mut sources = Sources::default();
    let graph = load(
        RootSource::File(&main.expect("主模块路径")),
        &mut sources,
        &CompileCache::new(),
    )
    .expect("深依赖链应可加载");
    assert_eq!(graph.order().len(), DEPTH);
    assert_eq!(graph.order().last().map(ModuleId::as_str), Some("m0"));
}

#[test]
fn empty_use_loads_nothing() {
    let graph = load_unlinked("empty_use", &[], r#"@Use[{}, "missing"]; nil"#);
    assert_eq!(graph.order().len(), 1);
}

#[test]
fn rejects_duplicate_use() {
    let error = load_unlinked_error(
        "duplicate",
        &[("lib/a.ksl", "@Data[A, {X[]}];")],
        r#"@Use[{A}, "lib/a"]; @Use[{A}, "lib/a"];"#,
    );
    assert_error_kind!(error, ErrorKind::DuplicateUse { .. });
}

#[test]
fn rejects_cyclic_imports() {
    let error = load_unlinked_error(
        "cycle",
        &[("lib/a.ksl", r#"@Use[{B}, "../main"]; @Data[A, {X[]}];"#)],
        r#"@Use[{A}, "lib/a"];"#,
    );
    assert_error_kind!(error, ErrorKind::CyclicImport { .. });
}

#[test]
fn module_paths_always_append_extension() {
    let error = load_unlinked_error(
        "suffix",
        &[("lib/a.ksl", "@Data[A, {X[]}];")],
        r#"@Use[{A}, "lib/a.ksl"];"#,
    );
    assert!(matches!(
        error.kind(),
        Some(ErrorKind::ModuleReadFailed { path, .. }) if path.ends_with("lib/a.ksl.ksl")
    ));
}

#[test]
fn project_relative_imports_cannot_escape_root() {
    let error = load_unlinked_error("escape", &[], r#"@Use[{A}, "../a"];"#);
    assert_error_kind!(error, ErrorKind::ModulePathEscapesRoot { .. });
}

#[test]
fn absolute_module_paths_are_rejected() {
    let error = load_error("absolute", &[], r#"@Use[{A}, "/a"];"#);
    assert!(matches!(
        error.kind(),
        Some(ErrorKind::InvalidModulePath { path }) if path == "/a"
    ));
}

#[test]
fn tail_use_and_export_are_declarations() {
    let graph = load_ok(
        "tail_decls",
        &[("lib/a.ksl", r"@Data[A, {C[]}]; @Export[^A]")],
        r#"@Use[{^A}, "lib/a"]"#,
    );
    assert_eq!(graph.order[0].as_str(), "lib/a");
}

#[test]
fn rejects_multiple_export_statements() {
    let error = load_error(
        "export",
        &[],
        r"@Let[x, 1]; @Export[x]; @Let[y, 2]; @Export[y];",
    );
    assert_error_kind!(error, ErrorKind::MultipleExportStatements { .. });
}

#[test]
fn rejects_multiple_main_statements() {
    let error = load_error("multiple_main", &[], r"@Main[nil]; @Main[nil];");
    assert_error_kind!(error, ErrorKind::MultipleMainStatements { .. });
}

#[test]
fn main_is_extracted_as_entry_declaration() {
    let graph = load_ok("main_entry", &[], "@Main[nil];\n");
    let module = graph.get(&graph.root).expect("根模块应存在");
    assert!(module.program.main.is_some(), "入口声明应被抽取");
    assert!(module.program.tail.is_none(), "程序尾部不应保留 @Main");
    assert!(
        module
            .program
            .main
            .as_ref()
            .is_some_and(|main| main.ty == ksl_base::types::Type::Nil),
        "入口应记录 nil 类型"
    );
}

#[test]
fn module_tail_must_be_nil() {
    let error = load_error("main_tail_non_nil", &[], r"@Main[nil]; 40");
    assert_error_kind!(error, ErrorKind::UnusedValue { .. });

    let error = load_error("tail_non_nil", &[], "40\n");
    assert_error_kind!(error, ErrorKind::UnusedValue { .. });
}

#[test]
fn module_tail_nil_or_discard_is_allowed() {
    load_ok("main_tail_discarded", &[], r"@Main[nil]; @Let[_, 40];");
    load_ok("tail_nil", &[], "nil\n");
}

#[test]
fn virtual_root_resolves_relative_paths() {
    let root = temp_root("virtual");
    write(&root, "lib/a.ksl", LIB_A_DATA_EMPTY);
    let mut sources = Sources::default();
    let program = virtual_program(&mut sources, "<交互>", r#"@Use[{^A}, "lib/a"];"#);
    let graph = load(
        RootSource::Virtual {
            dir: root.path(),
            name: "<交互>",
            program: Box::new(program),
            cached_imports: CachedImports::Reject,
        },
        &mut sources,
        &CompileCache::new(),
    )
    .expect("行内导入应可加载");
    assert_eq!(order_of(graph.order()), ["lib/a", "<交互>"]);
    assert!(graph.get(&ModuleId::new("lib/a".to_string())).is_some());
}

#[test]
fn virtual_root_participates_in_cycle_detection() {
    let root = temp_root("virtual_cycle");
    write(&root, "main.ksl", "@Let[disk, 1i64]; @Export[disk];");
    write(
        &root,
        "lib/a.ksl",
        r#"@Use[{disk}, "../main"]; @Let[x, disk]; @Export[x];"#,
    );
    let mut sources = Sources::default();
    let program = virtual_program(&mut sources, "main", r#"@Use[{x}, "lib/a"];"#);
    let error = load(
        RootSource::Virtual {
            dir: root.path(),
            name: "main",
            program: Box::new(program),
            cached_imports: CachedImports::Reject,
        },
        &mut sources,
        &CompileCache::new(),
    )
    .expect_err("反向导入虚拟根应报循环依赖");
    assert_error_kind!(error, ErrorKind::CyclicImport { .. });
}

#[test]
fn external_library_uses_library_scope_identity() {
    use std::collections::BTreeMap;
    use std::fs;

    let root = temp_root("external_lib");
    let shared = root.path().join("shared/ui");
    let app = root.path().join("app");
    fs::create_dir_all(&shared).expect("外部库目录应可创建");
    fs::create_dir_all(&app).expect("应用目录应可创建");
    fs::write(
        shared.join("button.ksl"),
        r"@Data[Button, {Btn[]}]; @Export[^Button];",
    )
    .expect("库子模块应可写入");
    fs::write(
        shared.join("ui.ksl"),
        r#"@Use[{^Button}, "button"]; @Export[^Button];"#,
    )
    .expect("库索引应可写入");
    let main = app.join("main.ksl");
    fs::write(
        &main,
        r#"@Use[{^Button}, "$lib/ui"]; @Let[_, Button/Btn[]]; nil"#,
    )
    .expect("主模块应可写入");

    let mut cache = CompileCache::new();
    cache.set_libraries(BTreeMap::from([("ui".to_string(), shared.join("ui.ksl"))]));
    let mut sources = Sources::default();
    let graph = load(RootSource::File(&main), &mut sources, &cache).expect("外部库应可加载");
    let order: Vec<&str> = graph.order().iter().map(ModuleId::as_str).collect();
    assert_eq!(order, ["$lib/ui/button", "$lib/ui", "main"]);
}

#[test]
fn external_library_cannot_escape_its_root() {
    use std::collections::BTreeMap;
    use std::fs;

    let root = temp_root("external_escape");
    let shared = root.path().join("shared/ui");
    let app = root.path().join("app");
    fs::create_dir_all(&shared).expect("外部库目录应可创建");
    fs::create_dir_all(&app).expect("应用目录应可创建");
    fs::write(
        root.path().join("shared/secret.ksl"),
        r"@Def[secret, [] : i64, 1]; @Export[secret];",
    )
    .expect("库外模块应可写入");
    fs::write(
        shared.join("ui.ksl"),
        r#"@Use[{secret}, "../secret"]; @Export[secret];"#,
    )
    .expect("库索引应可写入");
    let main = app.join("main.ksl");
    fs::write(&main, r#"@Use[{secret}, "$lib/ui"]; @Let[_, secret[]]; nil"#)
        .expect("主模块应可写入");

    let mut cache = CompileCache::new();
    cache.set_libraries(BTreeMap::from([("ui".to_string(), shared.join("ui.ksl"))]));
    let mut sources = Sources::default();
    let error = load(RootSource::File(&main), &mut sources, &cache)
        .expect_err("库内相对导入不应越出库根");
    assert_error_kind!(error, ErrorKind::ModulePathEscapesRoot { .. });
}

#[test]
fn internal_library_keeps_project_relative_identity() {
    use std::collections::BTreeMap;

    let root = temp_root("internal_lib");
    write(
        &root,
        "lib/greet.ksl",
        r#"@Def[greet, [] : string, "hello"]; @Export[greet];"#,
    );
    let main = write_path(
        &root,
        "main.ksl",
        r#"@Use[{greet}, "$lib/greet"]; @Let[_, greet[]]; nil"#,
    );
    let mut cache = CompileCache::new();
    cache.set_libraries(BTreeMap::from([(
        "greet".to_string(),
        root.path().join("lib/greet.ksl"),
    )]));
    let mut sources = Sources::default();
    let graph = load(RootSource::File(&main), &mut sources, &cache).expect("项目库应可加载");
    let order: Vec<&str> = graph.order().iter().map(ModuleId::as_str).collect();
    assert_eq!(order, ["lib/greet", "main"]);
}
