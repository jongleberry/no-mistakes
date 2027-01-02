use super::{expr_lit_str, is_manifest_env, standard_name};
use syn::{parse::Parser, Expr, Token};

#[derive(PartialEq)]
pub(super) enum Origin {
    File,
    Manifest,
    // Keep Cargo's candidate, but joining a suffix without a slash invents an edge.
    Sibling,
}

pub(super) fn extract_include_path(tokens: &proc_macro2::TokenStream) -> Option<(String, Origin)> {
    let expr = syn::parse2::<Expr>(tokens.clone()).ok()?;
    if let Some(s) = expr_lit_str(&expr) {
        return Some((s, Origin::File));
    }
    let Expr::Macro(concat) = expr else {
        return None;
    };
    if standard_name(&concat.mac)? != "concat" {
        return None;
    }
    let parser = syn::punctuated::Punctuated::<Expr, Token![,]>::parse_terminated;
    let args = parser.parse2(concat.mac.tokens).ok()?;
    let mut iter = args.iter();
    if !is_manifest_env(iter.next()?) {
        return None;
    }
    let mut rest = String::new();
    for arg in iter {
        rest.push_str(&expr_lit_str(arg)?);
    }
    let origin = if rest.starts_with('/') {
        Origin::Manifest
    } else {
        Origin::Sibling
    };
    (!rest.is_empty()).then(|| (rest.trim_start_matches('/').to_string(), origin))
}
