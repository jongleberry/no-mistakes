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
mod parse_functions;
mod parse_macros;
mod parse_path;
mod parse_scope;
mod parse_use;
mod resolve;
mod resolve_cargo_deps;
mod resolve_cargo_manifest;
mod resolve_cargo_workspace;
mod resolve_generics;
mod resolve_glob_targets;
mod resolve_globs;
mod resolve_helpers;
mod resolve_index;
mod resolve_items;
mod resolve_methods;
mod resolve_mod_links;
mod resolve_modules;
mod resolve_paths;
mod resolve_paths_head;
mod resolve_state;
mod resolve_target;
mod resolve_targets;
mod resolve_type_modules;
mod resolve_type_paths;
mod resolve_visibility;
mod resolve_visibility_paths;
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
    let (packages, target_info) = resolve_cargo_deps::discover_package_deps(
        root,
        &package_roots,
        &files,
        sources,
        &mut parse_errors,
    );
    let (child_mod_files, parent_mod_files) =
        resolve_mod_links::build_mod_links(&files, &target_info);
    let file_crates = resolve_targets::map_file_crates(&files, &target_info, &parent_mod_files);
    let index = resolve_index::RustCallIndex::new(
        &files,
        file_crates,
        packages,
        target_info,
        child_mod_files,
        parent_mod_files,
    );
    let (edges, callable_nodes, call_sites) = index.resolve_all(traversal, interner);
    RustInvocationOutput {
        edges,
        callable_nodes,
        call_sites,
        syntax_gaps,
        parse_errors,
    }
}
