use super::declaration_lines::unzip_declaration_records;
use super::facts::{
    configured_roots, files_under, owning_package, rust_module_from_path, LangFactMap,
    LangFileFacts,
};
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
use crate::codebase::ts_source::SourceStore;
#[path = "rust_links_fallback.rs"]
mod fallback_links;
use fallback_links::{rust_imports, rust_mod_names};
use std::path::{Path, PathBuf};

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
    let files = files_under(all_files, &roots, "rs");
    let mut facts = super::facts::collect_files_parallel(files, |path| {
        parse_rust_file(root, path, &roots, packages, sources)
    });
    record_rust_path_deps(&roots, packages, sources, &mut facts);
    facts
}

fn parse_rust_file(
    root: &Path,
    path: &Path,
    roots: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
) -> Option<LangFileFacts> {
    let source = sources.read_path(path).ok()?;

    let package = owning_package(path, roots, packages);
    let package_root = package.as_ref().map(|name| {
        crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, Path::new(name)))
    });
    let src_root = package_root.as_ref().map(|pkg| {
        let src = pkg.join("src");
        if src.is_dir() {
            src
        } else {
            pkg.clone()
        }
    });
    let module = src_root
        .as_ref()
        .and_then(|pkg| rust_module_from_path(pkg, path));
    sources.record_rust_parse();
    let syntax = syn::parse_file(&source);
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
    let (imports, mods) = match parsed_rs {
        Some(file) => crate::codebase::dependencies::graph::rust_test_facts::ordinary_links(
            sources,
            &file,
            module.as_deref(),
            path,
            package_root.as_deref(),
            |target| rust_module_from_path(src_root.as_deref()?, target),
        ),
        None => {
            sources.save_rust_projection(path, None);
            let text = strip_comments_keep_strings_rust(&source);
            (
                rust_imports(&text, module.as_deref()),
                rust_mod_names(&text, path, src_root.as_deref()),
            )
        }
    };
    Some(LangFileFacts {
        path: path.to_path_buf(),
        package,
        module: module.clone(),
        imports,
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
    })
}

fn record_rust_path_deps(
    roots: &[PathBuf],
    packages: &[String],
    sources: &SourceStore,
    facts: &mut LangFactMap,
) {
    for (pkg_root, pkg_name) in roots.iter().zip(packages.iter()) {
        for dep in rust_path::cargo_path_deps(sources, &pkg_root.join("Cargo.toml")) {
            if let Some(target) = owning_package(&dep, roots, packages) {
                if target != *pkg_name {
                    facts
                        .package_path_deps
                        .insert((pkg_name.trim_end_matches('/').to_string(), target));
                }
            }
        }
    }
}
