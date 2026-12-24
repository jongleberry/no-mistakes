use super::declaration_lines::unzip_declaration_records;
use super::facts::{
    configured_roots, files_under, rust_module_from_path, LangFactMap, LangFileFacts,
};
use super::source_text::{read_manifest, read_or_record, SourceLanguage};
use super::strip::strip_comments_keep_strings_rust;
#[path = "rust_http.rs"]
mod http;
#[path = "rust_fallback.rs"]
mod rust_fallback;
#[path = "rust_path.rs"]
mod rust_path;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "rust_path_tests.rs"]
mod rust_path_tests;
#[path = "rust_syn.rs"]
mod rust_syn;
#[path = "rust_use.rs"]
mod rust_use;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "rust_use_tests.rs"]
mod rust_use_tests;
#[path = "rust_unlisted.rs"]
mod unlisted;
use crate::codebase::dependencies::graph::rust_test_facts::{
    ordinary_links, ordinary_workspace, ExternalPaths, OrdinaryWorkspace,
};
use crate::codebase::ts_source::SourceStore;
#[path = "rust_links_fallback.rs"]
mod fallback_links;
#[path = "rust_workspace_edges.rs"]
mod workspace_edges;
use fallback_links::{rust_imports, rust_mod_names};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use workspace_edges::{apply_workspace_facts, resolve_file_location};

pub(crate) fn extract_rust_routes_from_file(
    parsed: &syn::File,
) -> Vec<super::http_evidence::NativeRouteFact> {
    http::extract_from_file(parsed)
}

pub(crate) fn collect_rust_facts(
    root: &Path,
    all_files: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
) -> LangFactMap {
    let roots = configured_roots(root, packages);
    let workspace = ordinary_workspace(root, all_files, &roots, packages, sources);
    let files: Vec<PathBuf> = files_under(all_files, &roots, "rs")
        .into_iter()
        .filter(|path| !workspace.is_excluded_file(path))
        .collect();
    let scanned_files = files.len();
    let parsed: Vec<_> = files
        .par_iter()
        .map(|path| {
            (
                path.clone(),
                parse_rust_file(root, path, &roots, packages, &workspace, sources),
            )
        })
        .collect();
    let mut unread_files = BTreeSet::new();
    let mut file_facts = Vec::new();
    let mut external_by_file = Vec::new();
    for (path, item) in parsed {
        match item {
            Some((file, external)) => {
                external_by_file.push((file.path.clone(), external));
                file_facts.push(file);
            }
            None => {
                unread_files.insert(path);
            }
        }
    }
    let mut facts = super::facts::index_parsed_files(file_facts);
    facts.scanned_files = scanned_files;
    facts.unread_files = unread_files;
    // A manifest that reads but does not parse is unread without a read error.
    for path in workspace.failed_manifests.iter().cloned() {
        let failed = read_manifest(path.clone(), SourceLanguage::Rust, sources);
        facts.unread_files.insert(failed.err().unwrap_or(path));
    }
    let unlisted = if roots.is_empty() {
        Vec::new()
    } else {
        unlisted::unlisted_links(all_files, &files, sources)
    };
    apply_workspace_facts(&workspace, &external_by_file, &unlisted, &mut facts);
    // Saved for Cargo ownership, which must not parse these files again.
    for (path, external) in external_by_file.into_iter().chain(unlisted) {
        sources.save_rust_projection(&path, external.into_projection());
    }
    facts
}

fn parse_rust_file(
    root: &Path,
    path: &Path,
    roots: &[PathBuf],
    packages: &[String],
    workspace: &OrdinaryWorkspace,
    sources: &SourceStore,
) -> Option<(LangFileFacts, ExternalPaths)> {
    let source = read_or_record(path, SourceLanguage::Rust, sources)?;
    let loc = resolve_file_location(root, path, roots, packages, workspace);
    let (package, package_root, src_root, module) =
        (loc.package, loc.package_root, loc.src_root, loc.module);
    sources.record_rust_parse();
    let syntax = syn::parse_file(&source);
    if let Err(error) = &syntax {
        sources.record_rust_parse_error_line(path, error.span().start().line);
    }
    if let Some(plan) = sources.rust_scans.get() {
        plan.project(path, syntax.as_ref());
    }
    let parsed_rs = syntax.ok();
    let mut capture_lines = Default::default();
    let (records, re_exports, references, path_modules) = if let Some(file) = parsed_rs.as_ref() {
        let parsed = rust_syn::extract_rust_syn(file, module.as_deref());
        capture_lines = parsed.capture_lines;
        (
            parsed.declarations,
            parsed.re_exports,
            parsed.references,
            parsed.path_modules,
        )
    } else {
        let masked = super::syntax_mask::rust(&source);
        (
            rust_fallback::fallback_declarations(&masked),
            Vec::new(),
            rust_fallback::fallback_references(&masked),
            Vec::new(),
        )
    };
    let (declarations, declaration_lines, declaration_kinds) = unzip_declaration_records(records);
    let routes = parsed_rs
        .as_ref()
        .map(http::extract_from_file)
        .unwrap_or_default();
    let route_handlers = super::http_evidence::route_pairs_from_facts(&routes);
    let http_call_facts = parsed_rs
        .as_ref()
        .map(super::http_clients::extract_rust_facts_from_file)
        .unwrap_or_default();
    let http_calls = super::http_evidence::call_paths_from_facts(&http_call_facts);
    let (imports, mods, external_paths) = match parsed_rs {
        Some(file) => {
            let links = ordinary_links(
                &file,
                module.as_deref(),
                path,
                package_root.as_deref(),
                |target| rust_module_from_path(src_root.as_deref()?, target),
            );
            (links.imports, links.mods, links.external_paths)
        }
        None => {
            let text = strip_comments_keep_strings_rust(&source);
            (
                rust_imports(&text, module.as_deref()),
                rust_mod_names(&text, path, src_root.as_deref()),
                ExternalPaths::default(),
            )
        }
    };
    Some((
        LangFileFacts {
            go_types: None,
            go_names: None,
            path: path.to_path_buf(),
            package,
            module,
            imports,
            resolved_imports: Vec::new(),
            named_imports: Vec::new(),
            path_modules,
            declarations,
            declaration_lines,
            declaration_kinds,
            capture_lines,
            re_exports,
            references,
            route_handlers,
            routes,
            http_calls,
            http_call_facts,
            queue_enqueues: Vec::new(),
            queue_workers: Vec::new(),
            mods,
        },
        external_paths,
    ))
}
