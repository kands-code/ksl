//! 模块入口, 项目配置与外部库.

use std::fs;

use common::{command, run_in, stderr, stdout};
use ksl_base::testutil::TempDir;

mod common;

fn temp_root() -> TempDir {
    let root = TempDir::new("ksl_cli_module_");
    fs::create_dir_all(root.path().join("lib")).expect("模块目录应可创建");
    root
}

#[test]
fn run_executes_module_program() {
    let root = temp_root();
    fs::write(
        root.path().join("lib/a.ksl"),
        r#"
@Data[A, {C[i64]}];
@Let[make, @Fn[[n : i64] : A, A/C[n]]];
@Let[show, @Fn[[v : A] : string, @Match[v, { (/C[n], f"{n}") }]]];
@Export[make, show, ^A];
"#,
    )
    .expect("依赖模块应可写入");
    fs::write(
        root.path().join("main.ksl"),
        r#"
@Use[{make, show}, "lib/a"];
@Let[v, make[42]];
Print[StringJoin[{show[v], "\n"}]];
nil
"#,
    )
    .expect("主模块应可写入");
    let output = command()
        .arg("run")
        .arg(root.path().join("main.ksl"))
        .output()
        .expect("命令行应可启动");
    assert!(output.status.success(), "模块执行失败: {}", stderr(&output));
    assert_eq!(stdout(&output), "42\n");
}

#[test]
fn run_uses_entry_library_config_and_extra_args() {
    let root = temp_root();
    fs::create_dir_all(root.path().join("sub")).expect("入口目录应可创建");
    fs::write(
        root.path().join("ksl.toml"),
        "entry = \"sub/main.ksl\"\nlibraries = [\"lib/b.ksl\"]\nextra_args = [\"tail\"]\n",
    )
    .expect("配置应可写入");
    fs::write(root.path().join("sub/a.ksl"), "@Let[x, 1i64]; @Export[x];\n")
        .expect("入口目录模块应可写入");
    fs::write(root.path().join("lib/b.ksl"), "@Let[y, 2i64]; @Export[y];\n")
        .expect("外部库应可写入");
    fs::write(
        root.path().join("sub/main.ksl"),
        r#"
@Use[{x}, "a"];
@Use[{y}, "$lib/b"];
@Let[args, Args[]];
Print[StringJoin[{f"{x} {y} ", StringJoin[args], "\n"}]];
nil
"#,
    )
    .expect("入口文件应可写入");

    let output = run_in(root.path(), &["run", "--", "head"], "");
    assert!(output.status.success(), "入口执行失败: {}", stderr(&output));
    assert_eq!(stdout(&output), "1 2 headtail\n");
}

#[test]
fn run_loads_transitive_modules_from_code() {
    let root = temp_root();
    fs::write(
        root.path().join("lib/a.ksl"),
        r"
@Def[f, [n : i64] : i64, AddI64[n, 1]];
@Export[f];
",
    )
    .expect("依赖模块应可写入");
    fs::write(
        root.path().join("lib/b.ksl"),
        r#"
@Use[{f}, "a"];
@Let[g, @Fn[[n : i64] : i64, MulI64[f[n], f[n]]]];
@Export[g];
"#,
    )
    .expect("模块应可写入");
    let output = run_in(
        root.path(),
        &[
            "run",
            "--code",
            r#"
@Use[{g}, "lib/b"];
@Let[x, g[20]];
Print[f"{x}\n"]
"#,
        ],
        "",
    );
    assert!(output.status.success(), "模块执行失败: {}", stderr(&output));
    assert_eq!(stdout(&output), "441\n");
}

#[test]
fn check_and_run_use_file_directory_as_module_root() {
    let root = temp_root();
    fs::write(root.path().join("ksl.toml"), "libraries = []\n").expect("项目配置应可写入");
    fs::write(
        root.path().join("util.ksl"),
        r"@Let[g, @Fn[[] : i64, 1]]; @Export[g];",
    )
    .expect("依赖应可写入");
    fs::write(
        root.path().join("lib/a.ksl"),
        r#"@Use[{g}, "../util"]; @Let[f, @Fn[[] : i64, g[]]];"#,
    )
    .expect("文档应可写入");

    for command in ["check", "run"] {
        let output = run_in(root.path(), &[command, "lib/a.ksl"], "");
        assert!(!output.status.success(), "{command} 应以文件目录为根");
        assert!(
            stderr(&output).contains("模块路径超出根目录"),
            "应报告路径越界: {}",
            stderr(&output)
        );
    }
}

#[test]
fn config_is_loaded_from_explicit_file_directory() {
    let parent = TempDir::new("ksl_cli_config_parent_");
    let project = parent.path().join("project");
    fs::create_dir_all(project.join("lib")).expect("项目目录应可创建");
    fs::write(project.join("ksl.toml"), "libraries = [\"lib/greet.ksl\"]\n")
        .expect("配置应可写入");
    fs::write(
        project.join("lib/greet.ksl"),
        r#"@Def[greet, [] : string, "hello"]; @Export[greet];"#,
    )
    .expect("库文件应可写入");
    fs::write(
        project.join("main.ksl"),
        r#"@Use[{greet}, "$lib/greet"]; @Let[text, greet[]]; Print[f"{text}\n"]; nil"#,
    )
    .expect("入口应可写入");
    let path = project.join("main.ksl");
    let path = path.to_str().expect("路径应为 UTF-8");

    let output = run_in(parent.path(), &["check", path], "");
    assert!(output.status.success(), "检查失败: {}", stderr(&output));

    let output = run_in(parent.path(), &["run", path], "");
    assert!(output.status.success(), "执行失败: {}", stderr(&output));
    assert_eq!(stdout(&output), "hello\n");
}

#[test]
fn rejects_invalid_config() {
    let root = temp_root();
    fs::write(root.path().join("ksl.toml"), "unknown = 1\n").expect("配置应可写入");
    fs::write(root.path().join("main.ksl"), "nil").expect("入口应可写入");
    let output = run_in(root.path(), &["run"], "");
    assert_eq!(output.status.code(), Some(2), "配置错误应以退出码 2 结束");
    assert!(stderr(&output).contains("未知配置项"), "{}", stderr(&output));
}

#[test]
fn rejects_unknown_library() {
    let root = temp_root();
    fs::write(root.path().join("ksl.toml"), "libraries = []\n").expect("配置应可写入");
    let outside = TempDir::new("ksl_cli_outside_");
    fs::write(
        outside.path().join("main.ksl"),
        r#"@Use[{greet}, "$lib/greet"]; nil"#,
    )
    .expect("外部入口应可写入");
    let path = outside.path().join("main.ksl");
    let output = run_in(
        root.path(),
        &["run", path.to_str().expect("路径应为 UTF-8")],
        "",
    );
    assert!(!output.status.success(), "配置不应作用于当前目录外的文件");
    assert!(stderr(&output).contains("未知的外部库"), "{}", stderr(&output));
}

#[test]
fn run_does_not_search_parent_config() {
    let parent = TempDir::new("ksl_cli_no_upward_");
    fs::create_dir_all(parent.path().join("lib")).expect("库目录应可创建");
    fs::create_dir_all(parent.path().join("child")).expect("子目录应可创建");
    fs::write(
        parent.path().join("ksl.toml"),
        "libraries = [\"lib/greet.ksl\"]\n",
    )
    .expect("外层配置应可写入");
    fs::write(
        parent.path().join("lib/greet.ksl"),
        r#"@Def[greet, [] : string, "hello"]; @Export[greet];"#,
    )
    .expect("库文件应可写入");
    fs::write(
        parent.path().join("child/main.ksl"),
        r#"@Use[{greet}, "$lib/greet"]; nil"#,
    )
    .expect("子目录入口应可写入");
    let path = parent.path().join("child/main.ksl");
    let output = run_in(
        parent.path(),
        &["run", path.to_str().expect("路径应为 UTF-8")],
        "",
    );
    assert!(!output.status.success(), "不应向上查找项目配置");
    assert!(stderr(&output).contains("未知的外部库"), "{}", stderr(&output));
}

#[test]
fn run_loads_external_library_with_submodules() {
    let parent = TempDir::new("ksl_cli_external_lib_");
    let shared = parent.path().join("shared/ui");
    let app = parent.path().join("app");
    fs::create_dir_all(&shared).expect("外部库目录应可创建");
    fs::create_dir_all(&app).expect("应用目录应可创建");
    fs::write(
        shared.join("button.ksl"),
        r"
@Data[Button, {Btn[string]}];
@Def[label, [button : Button] : string, @Match[button, { (/Btn[text], text) }]];
@Export[^Button, label];
",
    )
    .expect("库子模块应可写入");
    fs::write(
        shared.join("ui.ksl"),
        r#"
@Use[{^Button, label}, "button"];
@Export[^Button, label];
"#,
    )
    .expect("库索引应可写入");
    fs::write(app.join("ksl.toml"), "libraries = [\"../shared/ui/ui.ksl\"]\n")
        .expect("配置应可写入");
    fs::write(
        app.join("main.ksl"),
        r#"
@Use[{^Button, label}, "$lib/ui"];
@Let[button, Button/Btn["ok"]];
@Let[text, label[button]];
Print[StringJoin[{text, "\n"}]];
nil
"#,
    )
    .expect("入口应可写入");

    let output = run_in(&app, &["check", "main.ksl"], "");
    assert!(output.status.success(), "外部库检查失败: {}", stderr(&output));

    let output = run_in(&app, &["run", "main.ksl"], "");
    assert!(output.status.success(), "外部库执行失败: {}", stderr(&output));
    assert_eq!(stdout(&output), "ok\n");
}
