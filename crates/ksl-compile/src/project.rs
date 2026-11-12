//! 项目配置与项目根.
//!
//! `ksl.toml` 只在给定目录发现, 不向上搜索.
//! 配置提供入口, 库列表与附加参数; 运行文件的模块根取文件所在目录.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::root_dir_of;

/// 项目配置文件名.
pub const CONFIG_FILE: &str = "ksl.toml";

/// 项目配置.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectConfig {
    /// 默认入口; 相对配置文件目录.
    pub entry: Option<PathBuf>,
    /// 外部库名到库文件的映射; 库名取文件 stem.
    pub libraries: BTreeMap<String, PathBuf>,
    /// 追加在命令行脚本参数之后的参数.
    pub extra_args: Vec<String>,
}

/// 读取目录中的项目配置; 文件不存在时返回 `None`.
///
/// # Errors
///
/// 文件读取失败, TOML 解析失败, 键或值非法, 或库名重复时返回说明.
pub fn load_config(dir: &Path) -> Result<Option<ProjectConfig>, String> {
    let path = dir.join(CONFIG_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!("读取 {} 失败: {error}", path.display()));
        },
    };
    let table: toml::Table = toml::from_str(&text)
        .map_err(|error| format!("解析 {} 失败: {error}", path.display()))?;
    let mut config = ProjectConfig::default();
    for (key, value) in &table {
        match key.as_str() {
            "entry" => {
                let entry = value
                    .as_str()
                    .ok_or_else(|| "配置项 entry 必须是字符串".to_string())?;
                if entry.is_empty() {
                    return Err("配置项 entry 不能为空".to_string());
                }
                config.entry = Some(resolve_path(dir, entry));
            },
            "libraries" => {
                let items = value
                    .as_array()
                    .ok_or_else(|| "配置项 libraries 必须是字符串数组".to_string())?;
                for item in items {
                    let text = item
                        .as_str()
                        .ok_or_else(|| "配置项 libraries 必须是字符串数组".to_string())?;
                    let path = resolve_path(dir, text);
                    if path.extension().and_then(|ext| ext.to_str()) != Some("ksl") {
                        return Err(format!("库文件必须以 .ksl 结尾: {}", path.display()));
                    }
                    let name = path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .filter(|stem| !stem.is_empty())
                        .ok_or_else(|| format!("库文件缺少有效名字: {}", path.display()))?;
                    if config
                        .libraries
                        .insert(name.to_string(), path.clone())
                        .is_some()
                    {
                        return Err(format!("库名重复: {name}"));
                    }
                }
            },
            "extra_args" => {
                let items = value
                    .as_array()
                    .ok_or_else(|| "配置项 extra_args 必须是字符串数组".to_string())?;
                for item in items {
                    let text = item
                        .as_str()
                        .ok_or_else(|| "配置项 extra_args 必须是字符串数组".to_string())?;
                    config.extra_args.push(text.to_string());
                }
            },
            other => {
                return Err(format!("未知配置项: {other}"));
            },
        }
    }
    Ok(Some(config))
}

/// 读取启动目录的项目配置.
///
/// # Errors
///
/// 启动目录不可用或配置非法时返回说明.
pub fn load_current_config() -> Result<Option<ProjectConfig>, String> {
    let dir = std::env::current_dir().map_err(|error| format!("读取当前目录失败: {error}"))?;
    load_config(&dir)
}

/// 按启动目录与文档路径确定 LSP 项目根.
///
/// 文档位于启动目录下时取启动目录, 否则取文档所在目录.
#[must_use]
pub fn project_root(startup: &Path, file: &Path) -> PathBuf {
    let startup = std::fs::canonicalize(startup).unwrap_or_else(|_| startup.to_path_buf());
    let dir = root_dir_of(file);
    if dir.starts_with(&startup) {
        startup
    } else {
        dir
    }
}

/// 相对配置目录解析路径; 绝对路径保持不变.
fn resolve_path(dir: &Path, text: &str) -> PathBuf {
    let path = Path::new(text);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        dir.join(path)
    }
}
