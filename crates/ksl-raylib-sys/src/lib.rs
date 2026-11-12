//! raylib C 接口声明.
//!
//! 只声明当前后端使用的接口; 具体类型与函数按模块分开放置.
//! 链接由本 crate 的构建脚本完成.

use std::ffi::CString;

pub mod graphics;

/// 由字符串构造 C 字符串; 含 NUL 时返回 None.
#[must_use]
pub fn cstring(text: &str) -> Option<CString> {
    CString::new(text).ok()
}
