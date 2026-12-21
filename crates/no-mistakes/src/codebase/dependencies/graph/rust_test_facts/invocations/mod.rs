use crate::codebase::dependencies::graph::{
    CallTraversal, Edge, NodeId, PathInterner, ResolvedCallSite,
};
use crate::codebase::lang_frontends::native_syntax_gaps::NativeSyntaxGap;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap};
use no_mistakes_invocation::RepoPath;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

mod parse;
mod parse_bindings;
mod parse_calls;
mod parse_scope;
mod parse_use;
mod resolve;
mod resolve_helpers;
mod resolve_paths;
mod types;

pub(crate) struct RustInvocationOutput {
    pub edges: Vec<Edge>,
    pub callable_nodes: Vec<NodeId>,
    pub call_sites: Vec<ResolvedCallSite>,
    pub syntax_gaps: FxHashMap<PathBuf, Vec<NativeSyntaxGap>>,
    pub parse_errors: HashMap<PathBuf, String>,
}

pub(crate) fn collect_rust_invocations(
    root: &Path,
    all_files: &[PathBuf],
    rust_packages: &[String],
    sources: &SourceStore,
    traversal: CallTraversal,
    interner: &PathInterner,
) -> RustInvocationOutput {
    if rust_packages.is_empty() {
        return RustInvocationOutput {
            edges: Vec::new(),
            callable_nodes: Vec::new(),
            call_sites: Vec::new(),
            syntax_gaps: fx_map(),
            parse_errors: HashMap::new(),
        };
    }
    let package_roots: Vec<PathBuf> = rust_packages
        .iter()
        .map(|p| {
            crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
                root,
                p.trim_end_matches(['/', '\\']),
            ))
        })
        .collect();
    let rs_files: Vec<PathBuf> = all_files
        .iter()
        .filter(|p| {
            p.extension().and_then(|e| e.to_str()) == Some("rs")
                && package_roots.iter().any(|pkg| p.starts_with(pkg))
        })
        .cloned()
        .collect();
    let mut parsed_vec: Vec<(PathBuf, Result<types::RustFileInvocations, String>)> = rs_files
        .par_iter()
        .map(|path| {
            let res = match sources.read_path(path) {
                Ok(src) => Ok(parse::parse_rust_file(&src)),
                Err(err) => Err(err.to_string()),
            };
            (path.clone(), res)
        })
        .collect();
    parsed_vec.sort_by(|a, b| a.0.cmp(&b.0));

    let mut files = fx_map();
    let mut syntax_gaps = fx_map();
    let mut parse_errors = HashMap::new();
    for (path, res) in parsed_vec {
        match res {
            Ok(parsed) => {
                if !parsed.syntax_gaps.is_empty() {
                    syntax_gaps.insert(path.clone(), parsed.syntax_gaps.clone());
                }
                files.insert(path, parsed);
            }
            Err(err) => {
                parse_errors.insert(path, err);
            }
        }
    }
    let (crate_roots, file_crate) = resolve_helpers::index_crates(&package_roots, &files, sources);
    let (child_mod_files, parent_mod_files) = resolve_helpers::build_mod_links(&files);
    let index = resolve::RustCallIndex {
        files: &files,
        file_crate,
        crate_roots,
        child_mod_files,
        parent_mod_files,
    };
    let (edges, callable_nodes, call_sites) = index.resolve_all(traversal, interner);
    RustInvocationOutput {
        edges,
        callable_nodes,
        call_sites,
        syntax_gaps,
        parse_errors,
    }
}
