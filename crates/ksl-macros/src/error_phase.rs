//! 错误阶段派生.

use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, Fields, Ident, parse_macro_input};

/// 为错误枚举生成 `phase` 与 `name`.
pub(super) fn expand(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as syn::DeriveInput);
    let Data::Enum(data) = &input.data else {
        return syn::Error::new_spanned(&input, "Phase 只能用于枚举")
            .to_compile_error()
            .into();
    };
    let mut current: Option<Ident> = None;
    let mut phases = Vec::with_capacity(data.variants.len());
    let mut names = Vec::with_capacity(data.variants.len());
    for variant in &data.variants {
        for attr in &variant.attrs {
            if attr.path().is_ident("phase") {
                match attr.parse_args::<Ident>() {
                    Ok(value) => current = Some(value),
                    Err(err) => return err.to_compile_error().into(),
                }
            }
        }
        let Some(phase) = current.as_ref() else {
            return syn::Error::new_spanned(variant, "首个错误变体必须带有 #[phase(阶段)]")
                .to_compile_error()
                .into();
        };
        let name = &variant.ident;
        let pattern = match &variant.fields {
            Fields::Named(_) => quote! { Self::#name { .. } },
            Fields::Unnamed(_) => quote! { Self::#name(..) },
            Fields::Unit => quote! { Self::#name },
        };
        phases.push(quote! { #pattern => ErrorPhase::#phase });
        names.push(quote! { #pattern => stringify!(#name) });
    }
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    quote! {
        impl #impl_generics #name #ty_generics #where_clause {
            /// 错误所属阶段.
            #[must_use]
            pub fn phase(&self) -> ErrorPhase {
                match self {
                    #(#phases),*
                }
            }

            /// 错误种类名; 用于诊断分类.
            #[must_use]
            pub fn name(&self) -> &'static str {
                match self {
                    #(#names),*
                }
            }
        }
    }
    .into()
}
