//! 检查 miniaudio 源文件是否可用于 `miniaudio` 特性.

fn main() {
    println!("cargo:rerun-if-env-changed=DEP_MINIAUDIO_AVAILABLE");
    if std::env::var_os("CARGO_FEATURE_MINIAUDIO").is_none() {
        return;
    }
    assert!(
        std::env::var("DEP_MINIAUDIO_AVAILABLE").as_deref() == Ok("1"),
        "缺少 crates/ksl-miniaudio-sys/vendor 下的 miniaudio 源文件; 运行 \
         scripts/fetch-miniaudio.sh"
    );
}
