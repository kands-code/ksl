//! 链接 raylib.
//!
//! 优先读取 `RAYLIB_DIR`, 其次查找 crate 的 `vendor/` 目录.
//! 未找到时只报告元数据, 由启用后端的 crate 决定是否终止构建.

use std::env;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=RAYLIB_DIR");
    let Some(root) = find_raylib_root() else {
        println!("cargo:warning=未找到 raylib");
        println!("cargo:available=0");
        return;
    };
    println!("cargo:available=1");
    let lib = root.join("lib");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    match target_os.as_str() {
        "macos" => link_macos(&lib),
        "linux" => link_unix(&lib, "$ORIGIN"),
        "windows" => link_windows(&lib),
        other => panic!("暂不支持的目标系统: {other}"),
    }
}

/// 按 `RAYLIB_DIR` 或 `vendor/` 下的平台目录定位 raylib.
fn find_raylib_root() -> Option<PathBuf> {
    if let Some(root) = env::var_os("RAYLIB_DIR") {
        let root = PathBuf::from(root);
        assert!(
            root.join("include/raylib.h").exists(),
            "RAYLIB_DIR 缺少 include/raylib.h: {}",
            root.display()
        );
        return Some(root);
    }
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    find_in_vendor(&crate_dir.join("vendor"))
}

/// 在 vendor 目录中按目标平台选择 raylib.
fn find_in_vendor(vendor: &Path) -> Option<PathBuf> {
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let mut candidates = Vec::new();
    if let Ok(entries) = std::fs::read_dir(vendor) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.join("include/raylib.h").exists() {
                candidates.push(path);
            }
        }
    }
    candidates.sort();
    let matching: Vec<&PathBuf> = candidates
        .iter()
        .filter(|path| platform_name_matches(path, &os))
        .collect();
    let chosen = matching.last().copied()?;
    if candidates.len() > 1 {
        println!(
            "cargo:warning=vendor/ 下存在多个 raylib 目录, 使用 {}",
            chosen.display()
        );
    }
    Some(chosen.clone())
}

/// 目录名是否匹配目标平台.
fn platform_name_matches(path: &Path, os: &str) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    match os {
        "macos" => name.contains("macos") || name.contains("osx") || name.contains("darwin"),
        "linux" => name.contains("linux"),
        "windows" => {
            name.contains("windows")
                || name.contains("win64")
                || name.contains("win32")
                || name.contains("mingw")
                || name.contains("msvc")
        },
        _ => true,
    }
}

fn link_macos(lib: &Path) {
    let archive = lib.join("libraylib.a");
    if archive.exists() {
        // 复制到独立目录, 避免同一搜索路径中的 dylib 被优先选择.
        let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR 必然存在"));
        let link_dir = out.join("raylib");
        std::fs::create_dir_all(&link_dir).expect("创建 raylib 链接目录失败");
        let target = link_dir.join("libraylib.a");
        std::fs::copy(&archive, &target).expect("复制 libraylib.a 失败");
        println!("cargo:rerun-if-changed={}", archive.display());
        println!("cargo:rustc-link-search=native={}", link_dir.display());
        println!("cargo:rustc-link-lib=static=raylib");
        for framework in [
            "OpenGL",
            "Cocoa",
            "IOKit",
            "CoreAudio",
            "CoreVideo",
            "QuartzCore",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    } else {
        link_unix(lib, "@loader_path");
    }
}

fn link_unix(lib: &Path, origin: &str) {
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=dylib=raylib");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{origin}");
}

fn link_windows(lib: &Path) {
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=dylib=raylib");
    for system in ["winmm", "gdi32", "opengl32", "shell32"] {
        println!("cargo:rustc-link-lib={system}");
    }
}
