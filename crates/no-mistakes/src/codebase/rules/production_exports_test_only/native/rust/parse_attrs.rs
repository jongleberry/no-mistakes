use super::parse::{ParsedRustFile, RustUse};
use syn::{Attribute, Item, UseTree};

pub(super) fn collect_use_tree(
    tree: &UseTree,
    mod_path: &[String],
    scope: &[usize],
    prefix: &mut Vec<String>,
    is_reexport: bool,
    in_cfg_test: bool,
    out: &mut ParsedRustFile,
) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            collect_use_tree(&p.tree, mod_path, scope, prefix, is_reexport, in_cfg_test, out);
            prefix.pop();
        }
        UseTree::Group(g) => {
            for item in &g.items {
                collect_use_tree(item, mod_path, scope, prefix, is_reexport, in_cfg_test, out);
            }
        }
        UseTree::Name(n) => {
            let mut segs = prefix.clone();
            if n.ident != "self" {
                segs.push(n.ident.to_string());
            }
            if !segs.is_empty() {
                out.uses.push(RustUse {
                    mod_path: mod_path.to_vec(),
                    scope: scope.to_vec(),
                    segments: segs,
                    alias: None,
                    is_glob: false,
                    is_reexport,
                    in_cfg_test,
                    line: n.ident.span().start().line.max(1),
                });
            }
        }
        UseTree::Rename(r) => {
            let mut segs = prefix.clone();
            if r.ident != "self" {
                segs.push(r.ident.to_string());
            }
            if !segs.is_empty() {
                out.uses.push(RustUse {
                    mod_path: mod_path.to_vec(),
                    scope: scope.to_vec(),
                    segments: segs,
                    alias: Some(r.rename.to_string()),
                    is_glob: false,
                    is_reexport,
                    in_cfg_test,
                    line: r.rename.span().start().line.max(1),
                });
            }
        }
        UseTree::Glob(g) => {
            out.uses.push(RustUse {
                mod_path: mod_path.to_vec(),
                scope: scope.to_vec(),
                segments: prefix.clone(),
                alias: None,
                is_glob: true,
                is_reexport,
                in_cfg_test,
                line: g.star_token.span.start().line.max(1),
            });
        }
    }
}

pub(super) fn has_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if !attr.path().is_ident("cfg") {
            return false;
        }
        let mut found = false;
        let _ = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("test") {
                found = true;
            } else if meta.path.is_ident("all") {
                let _ = meta.parse_nested_meta(|inner| {
                    if inner.path.is_ident("test") {
                        found = true;
                    }
                    Ok(())
                });
            }
            Ok(())
        });
        found
    })
}

/// `#[cfg(test)]` or a test-runner attribute (`#[test]`, `#[tokio::test]`): the item only runs under test.
pub(super) fn is_test_item(attrs: &[Attribute]) -> bool {
    has_cfg_test(attrs)
        || attrs
            .iter()
            .any(|attr| attr.path().segments.last().is_some_and(|seg| seg.ident == "test"))
}

pub(super) fn item_has_cfg_test(item: &Item) -> bool {
    match item {
        Item::Fn(i) => has_cfg_test(&i.attrs),
        Item::Struct(i) => has_cfg_test(&i.attrs),
        Item::Enum(i) => has_cfg_test(&i.attrs),
        Item::Trait(i) => has_cfg_test(&i.attrs),
        Item::Type(i) => has_cfg_test(&i.attrs),
        Item::Const(i) => has_cfg_test(&i.attrs),
        Item::Static(i) => has_cfg_test(&i.attrs),
        Item::Mod(i) => has_cfg_test(&i.attrs),
        Item::Use(i) => has_cfg_test(&i.attrs),
        Item::Impl(i) => has_cfg_test(&i.attrs),
        Item::Macro(i) => has_cfg_test(&i.attrs),
        _ => false,
    }
}

pub(super) fn is_entrypoint(name: &str, attrs: &[Attribute], is_fn: bool) -> bool {
    if is_fn && name == "main" {
        return true;
    }
    attrs.iter().any(|attr| {
        let last = attr.path().segments.last().map(|s| s.ident.to_string());
        if matches!(
            last.as_deref(),
            Some(
                "no_mangle"
                    | "export_name"
                    | "proc_macro"
                    | "proc_macro_derive"
                    | "proc_macro_attribute"
                    | "napi"
                    | "wasm_bindgen"
            )
        ) {
            return true;
        }
        if last.as_deref() == Some("unsafe") {
            let mut inner_entry = false;
            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("no_mangle") || meta.path.is_ident("export_name") {
                    inner_entry = true;
                }
                Ok(())
            });
            return inner_entry;
        }
        false
    })
}

pub(super) fn extract_path_attr(attrs: &[Attribute]) -> Option<String> {
    for attr in attrs {
        if !attr.path().is_ident("path") {
            continue;
        }
        if let syn::Meta::NameValue(nv) = &attr.meta {
            if let syn::Expr::Lit(expr_lit) = &nv.value {
                if let syn::Lit::Str(lit) = &expr_lit.lit {
                    return Some(lit.value());
                }
            }
        }
    }
    None
}

/// An item-position macro call can generate public declarations the index never sees. A
/// `macro_rules!` definition and `include!` (reported by the reference visitor) do not.
pub(super) fn item_macro_unanalyzable(mac: &syn::ItemMacro) -> Option<(usize, String)> {
    if mac.ident.is_some() || mac.mac.path.is_ident("include") {
        return None;
    }
    let name = mac.mac.path.segments.last()?;
    Some((
        name.ident.span().start().line.max(1),
        format!("Rust macro `{}!` may generate public items that cannot be statically indexed", name.ident),
    ))
}
