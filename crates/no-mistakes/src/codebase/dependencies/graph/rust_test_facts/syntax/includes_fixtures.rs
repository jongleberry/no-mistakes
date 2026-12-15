use super::Parsed;
use crate::codebase::ts_resolver::normalize_path;
use std::path::Path;
use syn::parse::Parser;
use syn::{Expr, ItemMacro, Macro, Token};

#[path = "includes_fixtures_refs.rs"]
mod refs;
pub(in super::super) use refs::IncludeDecl;
pub(super) use refs::{record_helper_call, record_literal, record_method_chain};

pub(super) fn record_item_macro(parsed: &mut Parsed, item: &ItemMacro) {
    if item.ident.is_some() {
        parsed.has_macro_def = true;
        if item.attrs.iter().any(|a| a.path().is_ident("macro_export")) {
            parsed.has_macro_export = true;
        }
        return;
    }
    let last = item.mac.path.segments.last().map(|s| s.ident.to_string());
    if last.as_deref() == Some("include") {
        record_include(parsed, &item.mac);
        return;
    }
    let in_test_scope = parsed.test_only || parsed.test_module_depth > 0;
    if in_test_scope && !is_known_item_macro(last.as_deref()) {
        parsed.unjudgeable_test_macro = true;
    }
}

pub(super) fn record_expr_macro(parsed: &mut Parsed, mac: &Macro) {
    let last = mac.path.segments.last().map(|s| s.ident.to_string());
    match last.as_deref() {
        Some("include") => record_include(parsed, mac),
        Some("include_str") | Some("include_bytes") => {
            if let Some((path, manifest_relative)) = extract_include_path(&mac.tokens) {
                let prefix = if manifest_relative {
                    "manifest:"
                } else {
                    "file:"
                };
                parsed.fixture_refs.push(format!("{prefix}{path}"));
            } else {
                parsed.unresolved_fixture_include = true;
            }
        }
        _ => {}
    }
}

fn record_include(parsed: &mut Parsed, mac: &Macro) {
    if let Some((rel, manifest_relative)) = extract_include_path(&mac.tokens) {
        parsed.includes.push(IncludeDecl {
            scope: parsed.scope.clone(),
            path: std::path::PathBuf::from(rel),
            manifest_relative,
        });
    } else {
        parsed.unjudgeable_include = true;
    }
}

fn extract_include_path(tokens: &proc_macro2::TokenStream) -> Option<(String, bool)> {
    let expr = syn::parse2::<Expr>(tokens.clone()).ok()?;
    if let Some(s) = expr_lit_str(&expr) {
        return Some((s, false));
    }
    if let Expr::Macro(concat) = expr {
        if concat.mac.path.segments.last()?.ident == "concat" {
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

pub(super) fn is_manifest_env(expr: &Expr) -> bool {
    let Expr::Macro(mac) = expr else { return false };
    mac.mac
        .path
        .segments
        .last()
        .is_some_and(|s| s.ident == "env")
        && syn::parse2::<Expr>(mac.mac.tokens.clone())
            .ok()
            .and_then(|e| expr_lit_str(&e))
            .as_deref()
            == Some("CARGO_MANIFEST_DIR")
}

pub(super) fn expr_lit_str(expr: &Expr) -> Option<String> {
    if let Expr::Lit(lit) = expr {
        if let syn::Lit::Str(s) = &lit.lit {
            return Some(s.value());
        }
    }
    None
}

pub(super) fn strip_dotdot_fixture(raw: &str) -> Option<String> {
    let mut rest = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(raw));
    while let Some(r) = rest.strip_prefix("../") {
        rest = r.to_string();
    }
    while let Some(r) = rest.strip_prefix("./") {
        rest = r.to_string();
    }
    (rest.starts_with("test-cases/") || rest.starts_with("fixtures/")).then_some(rest)
}

fn portable_fixture_path(raw: &str) -> String {
    let slash = no_mistakes_invocation::RepoPath::slash_portable_cow(Path::new(raw));
    let normalized = normalize_path(Path::new(slash.as_ref()));
    no_mistakes_invocation::RepoPath::slash_portable_display(&normalized)
}

pub(super) fn normalize_fixture_literal(raw: &str) -> Option<String> {
    let norm = normalize_path(Path::new(raw));
    let portable = no_mistakes_invocation::RepoPath::slash_portable_display(&norm);
    strip_dotdot_fixture(&portable)
}

fn is_known_item_macro(name: Option<&str>) -> bool {
    matches!(
        name,
        Some(
            "include"
                | "include_str"
                | "include_bytes"
                | "ctor"
                | "declarative"
                | "thread_local"
                | "compile_error"
                | "cfg_if"
                | "lazy_static"
                | "bitflags"
        )
    )
}
