//! ksl 过程宏.
//!
//! 错误阶段按标注生成; 种类名取变体名, 标题与详情手写.

use proc_macro::TokenStream;

mod error_phase;

/// 为错误枚举生成 `phase` 与 `name`.
///
/// 变体按声明顺序归入当前阶段.
/// 遇到 `#[phase(阶段)]` 时切换到该阶段; 首个变体必须带阶段标记.
#[proc_macro_derive(Phase, attributes(phase))]
pub fn derive_phase(input: TokenStream) -> TokenStream {
    error_phase::expand(input)
}
