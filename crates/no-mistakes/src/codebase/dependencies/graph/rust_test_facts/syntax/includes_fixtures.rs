use super::super::RustUncertaintyKind;
use super::macros::standard_name;
use super::Parsed;
use syn::spanned::Spanned;
use syn::{ItemMacro, Macro};

#[path = "include_path.rs"]
mod include_path;
#[path = "includes_fixtures_refs.rs"]
mod refs;
use include_path::extract_include_path;
pub(super) use include_path::{
    expr_lit_str, is_manifest_env, normalize_fixture_literal, portable_fixture_path,
    strip_dotdot_fixture,
};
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
        if let Some(line) = parsed.item_include_line {
            parsed.uncertain(RustUncertaintyKind::UnjudgeableTestMacro, line);
        }
    }
}

// syn leaves macro_rules! bodies as token trees. An include in a nested
// expansion reads relative to the invocation, not necessarily this file.
fn contains_include(tokens: proc_macro2::TokenStream) -> Option<usize> {
    use proc_macro2::TokenTree;
    use syn::ext::IdentExt;
    tokens.into_iter().find_map(|token| match token {
        TokenTree::Group(group) => contains_include(group.stream()),
        TokenTree::Ident(name)
            if matches!(
                name.unraw().to_string().as_str(),
                "include" | "include_str" | "include_bytes"
            ) =>
        {
            Some(name.span().start().line)
        }
        _ => None,
    })
}

pub(super) fn record_item_macro(parsed: &mut Parsed, item: &ItemMacro) {
    let line = item.mac.span().start().line;
    if item.ident.is_some() && item.mac.path.is_ident("macro_rules") {
        parsed.has_macro_def = true;
        parsed.uncertain(RustUncertaintyKind::MacroDefinition, line);
        if let Some(include_line) = contains_include(item.mac.tokens.clone()) {
            parsed.unresolved_fixture_read = true;
            parsed.uncertain(RustUncertaintyKind::UnresolvedFixtureRead, include_line);
        }
        if item.attrs.iter().any(|a| a.path().is_ident("macro_export")) {
            parsed.has_macro_export = true;
        }
        return;
    }
    if standard_name(&item.mac).is_some_and(|name| name == "include") {
        if item.mac.path.is_ident("include") {
            parsed.item_include = true;
            parsed.item_include_line.get_or_insert(line);
        }
        record_include(parsed, &item.mac);
        if !could_shadow_include(parsed, &item.mac) {
            return;
        }
    }
    // Item tokens can declare the only test in an otherwise ordinary module.
    // Recognizing a macro name does not establish what its expansion reads.
    parsed.opaque_item = true;
    parsed.unjudgeable_test_macro = true;
    parsed.uncertain(RustUncertaintyKind::UnjudgeableTestMacro, line);
}

pub(super) fn record_expr_macro(parsed: &mut Parsed, mac: &Macro) {
    let line = mac.span().start().line;
    let last = standard_name(mac).map(ToString::to_string);
    let shadowed = could_shadow_include(parsed, mac);
    if shadowed
        && matches!(
            last.as_deref(),
            Some("include" | "include_str" | "include_bytes")
        )
    {
        parsed.unjudgeable_test_macro = true;
        parsed.unresolved_fixture_read = true;
        parsed.uncertain(RustUncertaintyKind::UnresolvedFixtureRead, line);
        parsed.uncertain(RustUncertaintyKind::UnjudgeableTestMacro, line);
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
                parsed.unresolved_fixture_read = true;
                parsed.uncertain(RustUncertaintyKind::UnresolvedFixtureRead, line);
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
            line: mac.span().start().line,
        });
    } else {
        parsed.unjudgeable_include = true;
        parsed.uncertain(
            RustUncertaintyKind::UnjudgeableInclude,
            mac.span().start().line,
        );
    }
}
