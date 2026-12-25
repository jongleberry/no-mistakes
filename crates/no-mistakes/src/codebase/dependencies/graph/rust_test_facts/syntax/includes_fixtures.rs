use super::macros::standard_name;
use super::Parsed;
use crate::codebase::ts_resolver::normalize_path;
use std::path::Path;
use syn::ext::IdentExt;
use syn::parse::Parser;
use syn::{Expr, ItemMacro, Macro, Token};

#[path = "includes_fixtures_refs.rs"]
mod refs;
pub(in super::super) use refs::IncludeDecl;
pub(super) use refs::{record_helper_call, record_literal, record_method_chain};

// Imports can appear after the invocation. A binding in either namespace
// could be a macro, and its expansion may introduce tests of its own.
pub(super) fn check_item_include(parsed: &mut Parsed) {
    if !parsed.item_include {
        return;
    }
    let bindings = parsed
        .bindings
        .iter()
        .chain(parsed.blocks.iter().flat_map(|block| &block.bindings));
    if bindings
        .map(|b| &b.name)
        .chain(&parsed.macro_defs)
        .any(|name| name == "include")
    {
        parsed.opaque_item = true;
        parsed.unjudgeable_test_macro = true;
        let kind = super::macros::conditions::Kind::UnjudgeableMacro;
        parsed.why.note(kind, None);
    }
}

// syn leaves macro_rules! bodies as token trees. An include in a nested
// expansion reads relative to the invocation, not necessarily this file.
fn contains_include(tokens: proc_macro2::TokenStream) -> bool {
    use proc_macro2::TokenTree;
    tokens.into_iter().any(|token| match token {
        TokenTree::Group(group) => contains_include(group.stream()),
        TokenTree::Ident(name) => matches!(
            name.unraw().to_string().as_str(),
            "include" | "include_str" | "include_bytes"
        ),
        _ => false,
    })
}

pub(super) fn record_item_macro(parsed: &mut Parsed, item: &ItemMacro) {
    let name = item.ident.as_ref().map(|name| name.unraw().to_string());
    parsed.macro_defs.extend(name.clone());
    if item.ident.is_some() && item.mac.path.is_ident("macro_rules") {
        parsed.macro_definition(item);
        let name = name.unwrap_or_default();
        parsed.unexpanded.macro_rules(name, item);
        if contains_include(item.mac.tokens.clone()) {
            parsed.unresolved_read(item);
        }
        if item.attrs.iter().any(|a| a.path().is_ident("macro_export")) {
            parsed.has_macro_export = true;
        }
        return;
    }
    if standard_name(&item.mac).is_some_and(|name| name == "include") {
        parsed.item_include |= item.mac.path.is_ident("include");
        record_include(parsed, &item.mac);
        if !could_shadow_include(parsed, &item.mac) {
            return;
        }
    } else {
        parsed.unexpanded.macro_call(&item.mac, parsed.spot());
    }
    // Item tokens can declare the only test in an otherwise ordinary module.
    // Recognizing a macro name does not establish what its expansion reads.
    parsed.opaque_item = true;
    parsed.opaque_macro(item);
}

pub(super) fn record_expr_macro(parsed: &mut Parsed, mac: &Macro) {
    let last = standard_name(mac).map(ToString::to_string);
    let shadowed = could_shadow_include(parsed, mac);
    if shadowed
        && matches!(
            last.as_deref(),
            Some("include" | "include_str" | "include_bytes")
        )
    {
        parsed.opaque_macro(mac);
        parsed.unresolved_read(mac);
    }
    match last.as_deref() {
        Some("include") => record_include(parsed, mac),
        Some("include_str") | Some("include_bytes") => {
            if let Some((path, manifest_relative)) = extract_include_path(&mac.tokens) {
                let prefix = if manifest_relative {
                    "manifest:"
                } else {
                    "file:"
                };
                let certainty = if shadowed { "computed:" } else { "" };
                parsed
                    .fixture_refs
                    .push(format!("{certainty}{prefix}{path}"));
            } else {
                parsed.unresolved_read(mac);
            }
        }
        _ => {}
    }
}

// A glob can provide an unqualified macro anywhere in its lexical scope,
// including before the import. Its expansion can read a different file.
fn could_shadow_include(parsed: &Parsed, mac: &Macro) -> bool {
    parsed.glob != super::imports::Glob::None && mac.path.get_ident().is_some()
}

fn record_include(parsed: &mut Parsed, mac: &Macro) {
    // Keep a possible attachment even when a glob leaves the macro unresolved.
    // A plan scoped to the fragment may exclude its enclosing source file.
    if let Some((rel, manifest_relative)) = extract_include_path(&mac.tokens) {
        parsed.includes.push(IncludeDecl {
            scope: parsed.scope.clone(),
            path: std::path::PathBuf::from(rel),
            manifest_relative,
            in_block: parsed.block.is_some(),
            test_only: parsed.gated_depth > 0,
        });
    } else {
        parsed.opaque_include(mac);
        parsed.unexpanded.macro_call(mac, parsed.spot());
    }
}

fn extract_include_path(tokens: &proc_macro2::TokenStream) -> Option<(String, bool)> {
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

pub(super) fn is_manifest_env(expr: &Expr) -> bool {
    let Expr::Macro(mac) = expr else { return false };
    standard_name(&mac.mac).is_some_and(|name| name == "env")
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
