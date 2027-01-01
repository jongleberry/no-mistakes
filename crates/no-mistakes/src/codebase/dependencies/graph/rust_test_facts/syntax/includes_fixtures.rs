use super::{macros::standard_name, Parsed};
use syn::ext::IdentExt;
mod path;
use path::{extract_include_path, Origin};
use syn::{Expr, ItemMacro, Macro};

pub(super) use super::fixture_paths::{
    normalize_fixture_literal, portable_fixture_path, strip_dotdot_fixture,
};

#[path = "includes_fixtures_refs.rs"]
mod refs;
pub(in super::super) use refs::IncludeDecl;
pub(super) use refs::{record_helper_call, record_literal, record_method_chain};

// Imports can appear after the invocation. A binding in either namespace
// could be a macro, and its expansion may introduce tests of its own.
pub(super) fn check_item_include(parsed: &mut Parsed) {
    if !parsed.includes.is_empty()
        && super::macros::possible_shadows(parsed)
            .any(|name| matches!(name.as_str(), "include" | "std" | "core"))
    {
        for inc in &mut parsed.includes {
            inc.expr_position = false;
        }
    }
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
        parsed.embed_scope.define(name.as_deref());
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
        record_include(parsed, &item.mac, false);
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

pub(super) fn visit_expr_macro(parsed: &mut Parsed, expr: &syn::ExprMacro) {
    use syn::visit::Visit;
    for attr in &expr.attrs {
        parsed.visit_attribute(attr);
    }
    let prev = std::mem::replace(&mut parsed.in_expr_macro, true);
    parsed.visit_macro(&expr.mac);
    parsed.in_expr_macro = prev;
}

pub(super) fn record_expr_macro(parsed: &mut Parsed, mac: &Macro, expr_position: bool) {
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
        Some("println") => refs::record_rerun(parsed, mac),
        Some("include") => record_include(parsed, mac, expr_position && !shadowed),
        Some("include_str") | Some("include_bytes") => {
            if let Some((path, origin)) = extract_include_path(&mac.tokens) {
                let base = if origin != Origin::File {
                    "manifest"
                } else {
                    "file"
                };
                let certainty = if shadowed { "computed:" } else { "" };
                let refs = &mut parsed.fixture_refs;
                if origin != Origin::Sibling && !parsed.embed_scope.shadows(mac) {
                    parsed.embeds.push(refs.len());
                }
                refs.push(format!("{certainty}{base}:{path}"));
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

fn record_include(parsed: &mut Parsed, mac: &Macro, expr_position: bool) {
    // Keep a possible attachment even when a glob leaves the macro unresolved.
    // A plan scoped to the fragment may exclude its enclosing source file.
    if let Some((rel, origin)) = extract_include_path(&mac.tokens) {
        parsed.includes.push(IncludeDecl {
            scope: parsed.scope.clone(),
            path: std::path::PathBuf::from(rel),
            manifest_relative: origin != Origin::File,
            in_block: parsed.block.is_some(),
            test_only: parsed.gated_depth > 0,
            expr_position,
        });
    } else {
        parsed.opaque_include(mac);
        parsed.unexpanded.macro_call(mac, parsed.spot());
    }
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
