//! 项目配置读取.

use std::fs;

use ksl_base::testutil::TempDir;
use ksl_compile::project::load_config;

fn root(tag: &str) -> TempDir {
    TempDir::new(tag)
}

#[test]
fn config_paths_are_relative_to_config_directory() {
    let root = root("ksl_project_config_");
    fs::write(
        root.path().join("ksl.toml"),
        "entry = \"main.ksl\"\nlibraries = [\"lib/ui/ui.ksl\", \"lib/theme.ksl\"]\nextra_args \
         = [\"tail\"]\n",
    )
    .expect("配置应可写入");
    let config = load_config(root.path())
        .expect("配置应可读取")
        .expect("配置应存在");
    assert_eq!(config.entry, Some(root.path().join("main.ksl")));
    assert_eq!(
        config.libraries.get("ui"),
        Some(&root.path().join("lib/ui/ui.ksl"))
    );
    assert_eq!(
        config.libraries.get("theme"),
        Some(&root.path().join("lib/theme.ksl"))
    );
    assert_eq!(config.extra_args, vec!["tail".to_string()]);
}

#[test]
fn duplicate_library_names_are_rejected() {
    let root = root("ksl_project_conflict_");
    fs::write(
        root.path().join("ksl.toml"),
        "libraries = [\"a/ui.ksl\", \"b/ui.ksl\"]\n",
    )
    .expect("配置应可写入");
    let error = load_config(root.path()).expect_err("重名库应报错");
    assert!(error.contains("库名重复"), "{error}");
}

#[test]
fn unknown_keys_and_bad_types_are_rejected() {
    let root = root("ksl_project_invalid_");
    fs::write(root.path().join("ksl.toml"), "unknown = 1\n").expect("配置应可写入");
    let error = load_config(root.path()).expect_err("未知键应报错");
    assert!(error.contains("未知配置项"), "{error}");

    fs::write(root.path().join("ksl.toml"), "libraries = \"a.ksl\"\n").expect("配置应可写入");
    let error = load_config(root.path()).expect_err("类型不符应报错");
    assert!(error.contains("libraries"), "{error}");
}
