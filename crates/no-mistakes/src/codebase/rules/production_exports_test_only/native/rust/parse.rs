use super::parse_attrs::{
    collect_use_tree, extract_path_attr, is_entrypoint, item_has_cfg_test, item_has_non_test_cfg,
    item_macro_unanalyzable, UseFlags,
};
use super::parse_bindings::{struct_is_pat_value, struct_ns, LocalShadow, RustNs};
use super::parse_refs::collect_refs;
use crate::codebase::ts_source::SourceStore;
use std::collections::HashMap;
use std::path::Path;
use syn::{Item, Visibility};
type VariantNamespaces = HashMap<String, RustNs>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RustVisibility {
    Public,
    Crate,
    Super,
    In(Vec<String>),
}

#[derive(Clone, Debug)]
pub(super) struct RustDecl {
    pub(super) mod_path: Vec<String>,
    pub(super) name: String,
    pub(super) line: usize,
    pub(super) vis: RustVisibility,
    pub(super) ns: RustNs,
    pub(super) is_pat_value: bool,
    pub(super) is_cfg_gated: bool,
}

#[derive(Clone, Debug)]
pub(super) struct RustModDecl {
    pub(super) parent_mod: Vec<String>,
    pub(super) name: String,
    pub(super) path_attr: Option<String>,
    pub(super) line: usize,
    pub(super) in_cfg_test: bool,
    pub(super) is_cfg_gated: bool,
}

#[derive(Clone, Debug)]
pub(super) struct RustUse {
    pub(super) mod_path: Vec<String>,
    pub(super) scope: Vec<usize>,
    pub(super) segments: Vec<String>,
    pub(super) alias: Option<String>,
    pub(super) is_glob: bool,
    pub(super) is_reexport: bool,
    pub(super) in_cfg_test: bool,
    pub(super) is_cfg_gated: bool,
    pub(super) line: usize,
}

#[derive(Clone, Debug)]
pub(super) struct RustPathRef {
    pub(super) mod_path: Vec<String>,
    pub(super) scope: Vec<usize>,
    pub(super) segments: Vec<String>,
    pub(super) in_cfg_test: bool,
}

#[derive(Clone, Debug)]
pub(super) struct RustIdentRef {
    pub(super) mod_path: Vec<String>,
    pub(super) scope: Vec<usize>,
    pub(super) name: String,
    pub(super) in_cfg_test: bool,
    pub(super) local_shadow: LocalShadow,
    pub(super) ns: Option<RustNs>,
    pub(super) is_pat_ident: bool,
}

#[derive(Clone, Debug)]
pub(super) struct RustItemBinding {
    pub(super) mod_path: Vec<String>,
    pub(super) scope: Vec<usize>,
    pub(super) name: String,
    pub(super) in_cfg_test: bool,
    pub(super) is_cfg_gated: bool,
    pub(super) ns: RustNs,
    pub(super) is_pat_value: bool,
}

#[derive(Default)]
pub(super) struct ParsedRustFile {
    pub(super) decls: Vec<RustDecl>,
    pub(super) enum_variants: HashMap<(Vec<String>, String), VariantNamespaces>,
    pub(super) mod_decls: Vec<RustModDecl>,
    pub(super) uses: Vec<RustUse>,
    pub(super) path_refs: Vec<RustPathRef>,
    pub(super) ident_refs: Vec<RustIdentRef>,
    pub(super) item_bindings: Vec<RustItemBinding>,
    pub(super) unanalyzable: Vec<(usize, String)>,
}

pub(super) fn parse_file(
    path: &Path,
    sources: &SourceStore,
) -> Result<ParsedRustFile, (usize, String)> {
    let source = sources
        .read_path(path)
        .map_err(|err| (1, format!("failed to read Rust source: {err}")))?;
    sources.record_rust_parse();
    let syntax = syn::parse_file(&source).map_err(|err| {
        (
            err.span().start().line.max(1),
            format!("Rust syntax error: {err}"),
        )
    })?;
    let mut parsed = ParsedRustFile::default();
    let mut mod_path = Vec::new();
    collect_items(&syntax.items, &mut mod_path, false, false, &mut parsed);
    collect_refs(&syntax, &mut parsed);
    Ok(parsed)
}

fn collect_items(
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
            Item::Fn(it) if !item_test => record_decl(mod_path, &it.sig.ident, &it.vis, &it.attrs, (true, RustNs::VALUE, false, item_cfg), out),
            Item::Struct(it) if !item_test => record_decl(mod_path, &it.ident, &it.vis, &it.attrs, (false, struct_ns(&it.fields), struct_is_pat_value(&it.fields), item_cfg), out),
            Item::Enum(it) if !item_test => {
                // Private enums also supply variants to local glob imports.
                if !item_cfg {
                    let variants = it.variants.iter()
                        .filter(|v| !super::parse_attrs::has_cfg_test(&v.attrs) && !super::parse_attrs::has_non_test_cfg(&v.attrs))
                        .map(|v| (v.ident.to_string(), struct_ns(&v.fields))).collect();
                    out.enum_variants.insert((mod_path.clone(), it.ident.to_string()), variants);
                }
                record_decl(mod_path, &it.ident, &it.vis, &it.attrs, (false, RustNs::TYPE, false, item_cfg), out);
            }
            Item::Trait(it) if !item_test => record_decl(mod_path, &it.ident, &it.vis, &it.attrs, (false, RustNs::TYPE, false, item_cfg), out),
            Item::Type(it) if !item_test => record_decl(mod_path, &it.ident, &it.vis, &it.attrs, (false, RustNs::TYPE, false, item_cfg), out),
            Item::Const(it) if !item_test => record_decl(mod_path, &it.ident, &it.vis, &it.attrs, (false, RustNs::VALUE, true, item_cfg), out),
            Item::Static(it) if !item_test => record_decl(mod_path, &it.ident, &it.vis, &it.attrs, (false, RustNs::VALUE, true, item_cfg), out),
            Item::Mod(it) => {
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
                let flags = UseFlags { is_reexport: !item_test && !matches!(it.vis, Visibility::Inherited), in_cfg_test: item_test, is_cfg_gated: item_cfg };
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
    let Some(vis) = parse_visibility(vis) else { return };
    let name = ident.to_string();
    if is_entrypoint(&name, attrs, is_fn) { return; }
    out.decls.push(RustDecl { mod_path: mod_path.to_vec(), name, line: ident.span().start().line.max(1), vis, ns, is_pat_value, is_cfg_gated });
}

fn parse_visibility(vis: &Visibility) -> Option<RustVisibility> {
    match vis {
        Visibility::Inherited => None,
        Visibility::Public(_) => Some(RustVisibility::Public),
        Visibility::Restricted(r) => {
            let segs: Vec<String> = r.path.segments.iter().map(|s| s.ident.to_string()).collect();
            match segs.as_slice() {
                [s] if s == "crate" => Some(RustVisibility::Crate),
                [s] if s == "super" => Some(RustVisibility::Super),
                [s] if s == "self" => None,
                _ => Some(RustVisibility::In(segs)),
            }
        }
    }
}
