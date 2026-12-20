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
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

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
    let text = strip_comments_keep_strings_rust(&source);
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
    let parsed_rs = syn::parse_file(&source).ok();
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
    Some(LangFileFacts {
        path: path.to_path_buf(),
        package,
        module: module.clone(),
        imports: rust_imports(&text, module.as_deref()),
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
        mods: rust_mod_names(&text, path, src_root.as_deref()),
    })
}

fn rust_mod_names(text: &str, path: &Path, src_root: Option<&Path>) -> Vec<String> {
    let mut mods = extract_named(text, rust_mod_re());
    if let Some(src_root) = src_root {
        for target in rust_path::path_attr_mods(text, path) {
            if let Some(module) = rust_module_from_path(src_root, &target) {
                mods.push(module);
            }
        }
    }
    mods.sort();
    mods.dedup();
    mods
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

fn rust_imports(source: &str, module: Option<&str>) -> Vec<String> {
    let mut imports = Vec::new();
    for cap in rust_use_re().captures_iter(source) {
        let kind = cap.get(1).map(|m| m.as_str()).unwrap_or("crate");
        let tree = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        for item in rust_use::expand_rust_use(tree) {
            imports.push(rust_use::qualify_rust_use(
                kind,
                &item.replace("::", "."),
                module,
            ));
        }
    }
    let prefixes: Vec<String> = imports
        .iter()
        .flat_map(|import| rust_use::rust_path_prefixes(import))
        .collect();
    imports.extend(prefixes);
    imports.sort();
    imports.dedup();
    imports
}

fn extract_named(source: &str, re: &Regex) -> Vec<String> {
    let mut values: Vec<String> = re
        .captures_iter(source)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str().replace("::", ".")))
        .collect();
    values.sort();
    values.dedup();
    values
}

fn rust_mod_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*(?:pub(?:\([^)]+\))?\s+)?mod\s+([A-Za-z_]\w*)\s*;").expect("mod")
    })
}

fn rust_use_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*(?:pub(?:\([^)]+\))?\s+)?use\s+(crate|super|self)::(.+?)\s*;")
            .expect("use")
    })
}
