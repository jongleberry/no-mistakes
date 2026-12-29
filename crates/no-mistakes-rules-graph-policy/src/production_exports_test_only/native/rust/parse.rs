use super::parse_bindings::{LocalShadow, RustNs};
use super::parse_items::collect_items;
use super::parse_refs::collect_refs;
use no_mistakes_core::codebase::ts_source::SourceStore;
use std::collections::HashMap;
use std::path::Path;
pub(super) type VariantNamespaces = HashMap<String, Vec<(RustNs, bool)>>;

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
    pub(super) module_vis: Vec<(Vec<String>, RustVisibility)>,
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
