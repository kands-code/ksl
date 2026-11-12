//! 仓库维护任务.
//!
//! 用法: `cargo xtask <任务>`; 任务列表见 `cargo xtask help`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ksl_base::source::Sources;
use ksl_catalog::capability::Capabilities;
use ksl_catalog::{builtin, forms, names, ops, reserved};
use ksl_compile::project::load_config;
use ksl_compile::{CompileCache, RootSource, compile, root_dir_of};
use ksl_diagnostics::diagnostic::render_error;

/// 每行排列的名字个数.
const NAMES_PER_LINE: usize = 8;

/// 任务列表.
const USAGE: &str = "\
用法: cargo xtask <任务>

任务:
  gen-lists        从 ksl-catalog 生成语法操作名单与编辑器名单
  check-programs   检查 examples 与 bench 下的 ksl 程序
  help             显示本帮助";

fn main() -> ExitCode {
    let Some(task) = std::env::args().nth(1) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let result = match task.as_str() {
        "gen-lists" => generate_lists(),
        "check-programs" => check_programs(),
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        },
        other => Err(format!("未知任务: {other}\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        },
    }
}

/// 从 ksl-catalog 生成语法操作名单与编辑器名单.
fn generate_lists() -> Result<(), String> {
    let root = workspace_root()?;
    let crate_dir = root.join("crates/ksl-treesitter");

    let builtins = sort_unique(builtin::specs().map(|spec| spec.name));
    let primitives = sort_unique(reserved::PRIMITIVE_TYPE_NAMES.iter().copied());
    let constructors =
        sort_unique(reserved::TYPE_CONSTRUCTOR_NAMES.iter().copied().chain(["Fn"]));
    let named_types = sort_unique(
        reserved::BUILTIN_DATA_TYPE_NAMES
            .iter()
            .chain(reserved::BUILTIN_OPAQUE_TYPE_NAMES.iter())
            .chain(ksl_catalog::graphics::OPAQUE_TYPE_NAMES.iter())
            .chain(ksl_catalog::audio::OPAQUE_TYPE_NAMES.iter())
            .copied(),
    );
    let special_forms = sort_unique(forms::special_form_names().filter(|name| {
        names::highlight_group(name) == Some(names::HighlightGroup::SpecialForm)
    }));
    let container_operations = sort_unique(
        forms::special_form_names()
            .chain(ops::operation_names())
            .filter(|name| {
                names::highlight_group(name) == Some(names::HighlightGroup::ContainerOperation)
            }),
    );

    let ops_path = crate_dir.join("ops.json");
    write_if_changed(&ops_path, &operation_families()?)?;

    let highlights_path = crate_dir.join("queries/highlights.scm");
    let highlights = read(&highlights_path)?;
    let highlights = replace_block(
        &highlights,
        "; BEGIN special forms",
        "; END special forms",
        &keyword_block(&special_forms, "@keyword"),
    )?;
    let highlights = replace_block(
        &highlights,
        "; BEGIN container operations",
        "; END container operations",
        &keyword_block(&container_operations, "@keyword.operator"),
    )?;
    let highlights = replace_block(
        &highlights,
        "; BEGIN builtins",
        "; END builtins",
        &builtin_block(&builtins),
    )?;
    let highlights = replace_block(
        &highlights,
        "; BEGIN primitive types",
        "; END primitive types",
        &type_block(&primitives, "@type.builtin"),
    )?;
    let highlights = replace_block(
        &highlights,
        "; BEGIN type constructors",
        "; END type constructors",
        &type_block(&constructors, "@type.constructor"),
    )?;
    write_if_changed(&highlights_path, &highlights)?;

    let mtsx_path = crate_dir.join(".helix/ksl.mtsx");
    let mtsx = read(&mtsx_path)?;
    let mtsx = replace_block(
        &mtsx,
        "// BEGIN special forms",
        "// END special forms",
        &dense_block(&special_forms),
    )?;
    let mtsx = replace_block(
        &mtsx,
        "// BEGIN operations",
        "// END operations",
        &dense_block(&container_operations),
    )?;
    let mtsx = replace_block(
        &mtsx,
        "// BEGIN builtins",
        "// END builtins",
        &dense_block(&builtins),
    )?;
    let mtsx = replace_block(
        &mtsx,
        "// BEGIN primitive types",
        "// END primitive types",
        &dense_block(&primitives),
    )?;
    let mtsx = replace_block(
        &mtsx,
        "// BEGIN type constructors",
        "// END type constructors",
        &dense_block(&constructors),
    )?;
    let mtsx = replace_block(
        &mtsx,
        "// BEGIN named types",
        "// END named types",
        &dense_block(&named_types),
    )?;
    write_if_changed(&mtsx_path, &mtsx)?;

    Ok(())
}

/// 检查 `examples` 与 `bench` 下的 ksl 程序.
fn check_programs() -> Result<(), String> {
    let root = workspace_root()?;
    let mut files = Vec::new();
    for dir in ["examples", "bench"] {
        collect_programs(&root.join(dir), &mut files)?;
    }
    files.sort();
    if files.is_empty() {
        return Err("未找到可检查的 ksl 程序".to_string());
    }

    let mut failures = 0;
    for file in &files {
        let root = root_dir_of(file);
        let mut cache = CompileCache::with_capabilities(Capabilities::all());
        match load_config(&root) {
            Ok(Some(config)) => cache.set_libraries(config.libraries),
            Ok(None) => {},
            Err(message) => {
                eprintln!("读取 {} 失败: {message}", root.display());
                failures += 1;
                continue;
            },
        }
        let mut sources = Sources::new();
        if let Err(error) = compile(RootSource::File(file), &mut sources, &mut cache) {
            eprintln!("{}", render_error(&sources, &error));
            failures += 1;
        }
    }
    if failures == 0 {
        Ok(())
    } else {
        Err(format!("{failures} 个程序检查失败"))
    }
}

/// 递归收集目录下的 `.ksl` 文件.
fn collect_programs(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|error| format!("读取 {} 失败: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("读取 {} 失败: {error}", dir.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("读取 {} 失败: {error}", path.display()))?;
        if file_type.is_dir() {
            collect_programs(&path, files)?;
        } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == "ksl") {
            files.push(path);
        }
    }
    Ok(())
}

/// 仓库根目录.
fn workspace_root() -> Result<&'static Path, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or_else(|| "xtask 缺少父目录".to_string())
}

/// 操作族名单的 JSON.
fn operation_families() -> Result<String, String> {
    let mut families: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    families.insert("LIST_OPS", ops::LIST_OPS.iter().map(|spec| spec.name).collect());
    families.insert("PAIR_OPS", ops::PAIR_OPS.iter().map(|spec| spec.name).collect());
    families.insert("DICT_OPS", ops::DICT_OPS.iter().map(|spec| spec.name).collect());
    families.insert("SET_OPS", ops::SET_OPS.iter().map(|spec| spec.name).collect());
    families.insert(
        "OPTION_OPS",
        ops::OPTION_OPS.iter().map(|spec| spec.name).collect(),
    );
    let mut json = serde_json::to_string_pretty(&families)
        .map_err(|error| format!("序列化 ops.json 失败: {error}"))?;
    json.push('\n');
    Ok(json)
}

/// 去重并按字典序排列.
fn sort_unique<'a>(items: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    items.into_iter().collect::<BTreeSet<_>>().into_iter().collect()
}

/// 关键字名单块; 用于 `highlights.scm`.
fn keyword_block(names: &[&str], capture: &str) -> String {
    let mut block = String::from("[\n");
    for name in names {
        let _ = writeln!(block, "  \"{name}\"");
    }
    let _ = writeln!(block, "] {capture}");
    block
}

/// 内置函数名单块; 用于 `highlights.scm`.
fn builtin_block(names: &[&str]) -> String {
    let mut block =
        String::from("((identifier) @function.builtin\n (#any-of? @function.builtin\n");
    for name in names {
        let _ = writeln!(block, "  \"{name}\"");
    }
    block.push_str("))\n");
    block
}

/// 类型名单块; 同时覆盖类型位置与普通标识符.
fn type_block(names: &[&str], capture: &str) -> String {
    let mut block = String::new();
    for kind in ["type_name", "identifier"] {
        let _ = write!(block, "(({kind}) {capture}\n (#any-of? {capture}\n");
        for name in names {
            let _ = writeln!(block, "  \"{name}\"");
        }
        block.push_str("))\n");
    }
    block
}

/// 紧凑名单块; 每行排列若干名字, 用于 MT 语法文件.
fn dense_block(names: &[&str]) -> String {
    let mut block = String::new();
    for chunk in names.chunks(NAMES_PER_LINE) {
        block.push_str("            \"");
        block.push_str(&chunk.join(" "));
        block.push_str("\"\n");
    }
    block
}

/// 替换标记之间的内容; 两个标记都必须在文中恰好出现一次.
fn replace_block(text: &str, begin: &str, end: &str, body: &str) -> Result<String, String> {
    for marker in [begin, end] {
        if text.matches(marker).count() != 1 {
            return Err(format!("标记必须恰好出现一次: {marker}"));
        }
    }
    let begin_offset = text.find(begin).ok_or_else(|| format!("缺少标记: {begin}"))?;
    let start = begin_offset + begin.len();
    let end_offset = start
        + text[start..]
            .find(end)
            .ok_or_else(|| format!("缺少标记: {end}"))?;
    let begin_line = text[..begin_offset].rfind('\n').map_or(0, |index| index + 1);
    let indent = &text[begin_line..begin_offset];
    let mut output = String::with_capacity(text.len() + body.len());
    output.push_str(&text[..start]);
    output.push('\n');
    output.push_str(body);
    output.push_str(indent);
    output.push_str(&text[end_offset..]);
    Ok(output)
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("读取 {} 失败: {error}", path.display()))
}

/// 写入文件并返回是否实际写入; 内容未变时保留原文件.
fn write_if_changed(path: &Path, content: &str) -> Result<bool, String> {
    if fs::read_to_string(path).is_ok_and(|existing| existing == content) {
        return Ok(false);
    }
    fs::write(path, content)
        .map_err(|error| format!("写入 {} 失败: {error}", path.display()))?;
    Ok(true)
}
