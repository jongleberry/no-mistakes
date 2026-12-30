use super::declaration_lines::unzip_declaration_records;
use super::facts::{
    configured_roots, files_under, rust_module_from_path, LangFactMap, LangFileFacts, RustMembers,
};
use super::source_text::SourceLanguage;
use super::strip::strip_comments_keep_strings_rust;
#[path = "rust_http.rs"]
mod http;
#[path = "rust_includes.rs"]
mod includes;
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
use crate::codebase::dependencies::graph::rust_test_facts::{
    ordinary_links, ordinary_workspace, ExternalPaths, OrdinaryWorkspace,
};
use crate::codebase::ts_source::SourceStore;
#[path = "rust_borrowed.rs"]
mod borrowed;
#[path = "rust_links_fallback.rs"]
mod fallback_links;
pub(crate) use borrowed::collect_compiled_files;
use borrowed::{find_borrowed, record_borrowed, record_unreadable};
#[path = "rust_read_paths.rs"]
mod read_paths;
#[path = "rust_workspace_edges.rs"]
mod workspace_edges;
use fallback_links::{rust_imports, rust_mod_names};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use workspace_edges::{apply_workspace_facts, resolve_file_location, unread_paths};

pub use http::extract_from_file as extract_rust_routes_from_file;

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
    let hs = dashmap::DashMap::new();
    let parse = |p: &Path| parse_rust_file(root, p, &roots, packages, &workspace, sources, &hs);
    let (parsed, include_gaps) =
        includes::parse_files(files, sources.inventory(), &roots, &workspace, parse);
    let scanned_files = parsed.len();
    let mut unread_files = Vec::new();
    let mut file_facts = Vec::new();
    let mut external_by_file = Vec::new();
    let mut rust_members = std::collections::BTreeMap::new();
    for (path, item) in parsed {
        if include_gaps.contains_key(&path) {
            continue;
        }
        match item {
            Ok((file, external, members)) => {
                external_by_file.push((file.path.clone(), external));
                rust_members.insert(file.path.clone(), members);
                file_facts.push(file);
            }
            Err(error) => unread_files.push((path, error)),
        }
    }
    let mut facts = super::facts::index_parsed_files(file_facts);
    http::link_cross_file(&mut facts, &hs.into_iter().collect());
    facts.rust_origins = sources.needs_rust_origins();
    facts.scanned_files = scanned_files;
    facts.include_gaps = include_gaps;
    facts.rust_members = rust_members;
    facts.unread_files = unread_paths(&workspace, &unread_files, sources);
    let (borrowed, unlisted) = find_borrowed(&workspace, all_files, &external_by_file, sources);
    let lost = apply_workspace_facts(&workspace, &external_by_file, &borrowed, &mut facts);
    sources.record_origin_traces(facts.rust_origin_traces);
    record_borrowed(root, &workspace, (borrowed, lost), &mut facts);
    record_unreadable(&workspace, &unread_files, &mut facts);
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
    http_summaries: &dashmap::DashMap<PathBuf, http::RustFileHttpSummary>,
) -> Result<(LangFileFacts, ExternalPaths, RustMembers), Arc<std::io::Error>> {
    // Rust requires UTF-8 even when the included file has a different extension.
    let source = sources.read_path(path).inspect_err(|error| {
        sources.record_unread_source(path, SourceLanguage::Rust, error);
    })?;
    let loc = resolve_file_location(root, path, roots, packages, workspace);
    let module = loc.module;
    sources.record_rust_parse();
    let syntax = syn::parse_file(&source);
    if let Err(error) = &syntax {
        sources.record_rust_parse_error_line(path, error.span().start().line);
    }
    if let Some(plan) = sources.rust_scans.get() {
        plan.project(path, syntax.as_ref());
    }
    let parsed_rs = syntax.ok();
    let (mut capture_lines, mut members, mut syn_paths) = Default::default();
    let has_deps = loc.local_deps.is_some_and(|d| !d.is_empty());
    let (records, re_exports, references, path_modules) = if let Some(file) = parsed_rs.as_ref() {
        let parsed = rust_syn::extract_rust_syn(file, module.as_deref(), has_deps, sources);
        capture_lines = parsed.capture_lines;
        members = parsed.members;
        syn_paths = (parsed.paths, parsed.type_paths);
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
    let (routes, http_call_facts) = parsed_rs
        .as_ref()
        .map(|f| {
            (
                http::extract_and_record(f, module.as_deref(), path, http_summaries),
                super::http_clients::extract_rust_facts_from_file(f),
            )
        })
        .unwrap_or_default();
    let http_calls = super::http_evidence::call_paths_from_facts(&http_call_facts);
    let (src, pkg) = (loc.src_root.as_deref(), loc.package_root.as_deref());
    let (imports, mods, mut external_paths) = match parsed_rs {
        Some(file) => {
            let links = ordinary_links(&file, module.as_deref(), path, pkg, |t| {
                rust_module_from_path(src?, t)
            });
            (links.imports, links.mods, links.external_paths)
        }
        None => {
            let text = strip_comments_keep_strings_rust(&source);
            (
                rust_imports(&text, module.as_deref()),
                rust_mod_names(&text, path, src),
                ExternalPaths::unparsed(&source),
            )
        }
    };
    if let Some(d) = loc.local_deps {
        read_paths::read_paths(&mut members, &syn_paths.0, &syn_paths.1, &external_paths, d);
    }
    Ok((
        LangFileFacts {
            path: path.to_path_buf(),
            package: loc.package,
            module,
            imports,
            import_lines: external_paths.take_import_lines(),
            path_modules,
            declarations,
            declaration_lines,
            declaration_kinds,
            capture_lines,
            re_exports,
            references,
            route_handlers: super::http_evidence::route_pairs_from_facts(&routes),
            routes,
            http_calls,
            http_call_facts,
            mods,
            ..Default::default()
        },
        external_paths,
        members,
    ))
}
