//! 检查 raylib 是否可用于 `raylib` 特性.

fn main() {
    println!("cargo:rerun-if-env-changed=DEP_RAYLIB_AVAILABLE");
    if std::env::var_os("CARGO_FEATURE_RAYLIB").is_none() {
        return;
    }
    assert!(
        std::env::var("DEP_RAYLIB_AVAILABLE").as_deref() == Ok("1"),
        "启用 raylib 特性但未找到 raylib; 设置 RAYLIB_DIR 或把发布包放到 \
         crates/ksl-raylib-sys/vendor/"
    );
}
