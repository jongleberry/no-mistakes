use super::super::macros::standard_name;
use crate::codebase::ts_resolver::normalize_path;
use std::path::Path;
use syn::parse::Parser;
use syn::{Expr, Token};

pub(crate) fn extract_include_path(tokens: &proc_macro2::TokenStream) -> Option<(String, bool)> {
    let expr = syn::parse2::<Expr>(tokens.clone()).ok()?;
    if let Some(s) = expr_lit_str(&expr) {
        return Some((s, false));
    }
    if let Expr::Macro(concat) = expr {
        if standard_name(&concat.mac)? == "concat" {
            let parser = syn::punctuated::Punctuated::<Expr, Token![,]>::parse_terminated;
            let args = parser.parse2(concat.mac.tokens).ok()?;
            let mut iter = args.iter();
            if is_manifest_env(iter.next()?) {
                let mut rest = String::new();
                for arg in iter {
                    rest.push_str(&expr_lit_str(arg)?);
                }
                if !rest.is_empty() {
                    return Some((rest.trim_start_matches('/').to_string(), true));
                }
            }
        }
    }
    None
}

pub(crate) fn is_manifest_env(expr: &Expr) -> bool {
    let Expr::Macro(mac) = expr else { return false };
    standard_name(&mac.mac).is_some_and(|name| name == "env")
        && syn::parse2::<Expr>(mac.mac.tokens.clone())
            .ok()
            .and_then(|e| expr_lit_str(&e))
            .as_deref()
            == Some("CARGO_MANIFEST_DIR")
}

pub(crate) fn expr_lit_str(expr: &Expr) -> Option<String> {
    if let Expr::Lit(lit) = expr {
        if let syn::Lit::Str(s) = &lit.lit {
            return Some(s.value());
        }
    }
    None
}

pub(crate) fn strip_dotdot_fixture(raw: &str) -> Option<String> {
    let mut rest = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(raw));
    while let Some(r) = rest.strip_prefix("../") {
        rest = r.to_string();
    }
    while let Some(r) = rest.strip_prefix("./") {
        rest = r.to_string();
    }
    (rest.starts_with("test-cases/") || rest.starts_with("fixtures/")).then_some(rest)
}

pub(crate) fn portable_fixture_path(raw: &str) -> String {
    let slash = no_mistakes_invocation::RepoPath::slash_portable_cow(Path::new(raw));
    let normalized = normalize_path(Path::new(slash.as_ref()));
    no_mistakes_invocation::RepoPath::slash_portable_display(&normalized)
}

pub(crate) fn normalize_fixture_literal(raw: &str) -> Option<String> {
    let norm = normalize_path(Path::new(raw));
    let portable = no_mistakes_invocation::RepoPath::slash_portable_display(&norm);
    strip_dotdot_fixture(&portable)
}
