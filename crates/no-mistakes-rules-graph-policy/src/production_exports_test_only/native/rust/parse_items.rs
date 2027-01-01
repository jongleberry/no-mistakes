use super::parse::{ParsedRustFile, RustDecl, RustModDecl, RustVisibility};
use super::parse_attrs::{
    collect_use_tree, extract_path_attr, is_entrypoint, item_has_cfg_test, item_has_non_test_cfg,
    item_macro_unanalyzable, UseFlags,
};
use super::parse_bindings::{struct_is_pat_value, struct_ns, RustNs};
use syn::{Item, Visibility};

pub(super) fn collect_items(
    items: &[Item],
    mod_path: &mut Vec<String>,
    in_cfg_test: bool,
    in_cfg_gated: bool,
    out: &mut ParsedRustFile,
) {
    for item in items {
        let item_test = in_cfg_test || item_has_cfg_test(item);
        let item_cfg = in_cfg_gated || item_has_non_test_cfg(item);
        match item {
            Item::Fn(it) if !item_test => record_decl(
                mod_path,
                &it.sig.ident,
                &it.vis,
                &it.attrs,
                (true, RustNs::VALUE, false, item_cfg),
                out,
            ),
            Item::Struct(it) if !item_test => record_decl(
                mod_path,
                &it.ident,
                &it.vis,
                &it.attrs,
                (
                    false,
                    struct_ns(&it.fields),
                    struct_is_pat_value(&it.fields),
                    item_cfg,
                ),
                out,
            ),
            Item::Enum(it) if !item_test => {
                if !item_cfg {
                    super::enum_glob::record(out, mod_path, it);
                }
                record_decl(
                    mod_path,
                    &it.ident,
                    &it.vis,
                    &it.attrs,
                    (false, RustNs::TYPE, false, item_cfg),
                    out,
                );
            }
            Item::Trait(it) if !item_test => record_decl(
                mod_path,
                &it.ident,
                &it.vis,
                &it.attrs,
                (false, RustNs::TYPE, false, item_cfg),
                out,
            ),
            Item::Type(it) if !item_test => record_decl(
                mod_path,
                &it.ident,
                &it.vis,
                &it.attrs,
                (false, RustNs::TYPE, false, item_cfg),
                out,
            ),
            Item::Const(it) if !item_test => record_decl(
                mod_path,
                &it.ident,
                &it.vis,
                &it.attrs,
                (false, RustNs::VALUE, true, item_cfg),
                out,
            ),
            Item::Static(it) if !item_test => record_decl(
                mod_path,
                &it.ident,
                &it.vis,
                &it.attrs,
                (false, RustNs::VALUE, true, item_cfg),
                out,
            ),
            Item::Mod(it) => {
                if !item_test {
                    let mut child = mod_path.to_vec();
                    child.push(it.ident.to_string());
                    let vis =
                        parse_visibility(&it.vis).unwrap_or_else(|| RustVisibility::In(Vec::new()));
                    out.module_vis.push((child, vis));
                }
                if let Some((_, nested)) = &it.content {
                    mod_path.push(it.ident.to_string());
                    collect_items(nested, mod_path, item_test, item_cfg, out);
                    mod_path.pop();
                } else {
                    out.mod_decls.push(RustModDecl {
                        parent_mod: mod_path.clone(),
                        name: it.ident.to_string(),
                        path_attr: extract_path_attr(&it.attrs),
                        line: it.ident.span().start().line.max(1),
                        in_cfg_test: item_test,
                        is_cfg_gated: item_cfg,
                    });
                }
            }
            Item::Use(it) => {
                let flags = UseFlags {
                    is_reexport: !item_test && !matches!(it.vis, Visibility::Inherited),
                    in_cfg_test: item_test,
                    is_cfg_gated: item_cfg,
                };
                collect_use_tree(&it.tree, mod_path, &[], &mut Vec::new(), flags, out);
            }
            Item::Macro(it) if !item_test => out.unanalyzable.extend(item_macro_unanalyzable(it)),
            _ => {}
        }
    }
}

fn record_decl(
    mod_path: &[String],
    ident: &syn::Ident,
    vis: &Visibility,
    attrs: &[syn::Attribute],
    (is_fn, ns, is_pat_value, is_cfg_gated): (bool, RustNs, bool, bool),
    out: &mut ParsedRustFile,
) {
    let Some(vis) = parse_visibility(vis) else {
        return;
    };
    let name = ident.to_string();
    if is_entrypoint(&name, attrs, is_fn) {
        return;
    }
    out.decls.push(RustDecl {
        mod_path: mod_path.to_vec(),
        name,
        line: ident.span().start().line.max(1),
        vis,
        ns,
        is_pat_value,
        is_cfg_gated,
    });
}

fn parse_visibility(vis: &Visibility) -> Option<RustVisibility> {
    match vis {
        Visibility::Inherited => None,
        Visibility::Public(_) => Some(RustVisibility::Public),
        Visibility::Restricted(r) => {
            let segs: Vec<String> = r
                .path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect();
            match segs.as_slice() {
                [s] if s == "crate" => Some(RustVisibility::Crate),
                [s] if s == "super" => Some(RustVisibility::Super),
                [s] if s == "self" => None,
                _ => Some(RustVisibility::In(segs)),
            }
        }
    }
}
