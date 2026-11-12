//! 编译 miniaudio 与 C shim, 并按目标平台补充链接.

use std::env;

fn main() {
    println!("cargo:rerun-if-changed=src/shim.c");
    println!("cargo:rerun-if-changed=src/shim.h");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_MINIAUDIO");

    if env::var_os("CARGO_FEATURE_MINIAUDIO").is_none() {
        println!("cargo:available=0");
        return;
    }

    for file in ["vendor/miniaudio.h", "vendor/stb_vorbis.c"] {
        println!("cargo:rerun-if-changed={file}");
        if !std::path::Path::new(file).is_file() {
            println!("cargo:warning=未找到 {file}, 运行 scripts/fetch-miniaudio.sh");
            println!("cargo:available=0");
            return;
        }
    }
    println!("cargo:available=1");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    let mut build = cc::Build::new();
    build
        .file("src/shim.c")
        .include("src")
        .include("vendor")
        .warnings(false);
    if target_os == "macos" {
        build.flag("-mmacosx-version-min=11.0");
    }
    build.compile("ksl_miniaudio");

    match target_os.as_str() {
        "linux" => {
            for lib in ["dl", "pthread", "m"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        },
        "android" => {
            for lib in ["dl", "m", "log"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        },
        _ => {},
    }
}
