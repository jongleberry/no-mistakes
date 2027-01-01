//! Published-entry closure: dot entry, export targets, and relative runtime edges.

use super::closure_aliases;
use super::entry_imports::{self, RuntimeImport};
use super::imports_map::ImportAliases;
use super::manifest::{self, entry_path, published_entry};
use no_mistakes_core::codebase::ts_resolver::{self, ImportResolver, TsConfig};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_json::Value;
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) struct ManifestFacts<'a> {
    pub value: &'a Value,
    pub declared: &'a BTreeSet<String>,
    pub aliases: &'a ImportAliases,
    pub include_children: &'a [&'a str],
}

pub(super) fn runtime_imports(
    root: &Path,
    dir: &Path,
    manifest: &ManifestFacts<'_>,
    own_package: &str,
    sources: &SourceStore,
    all_files: &[PathBuf],
) -> Result<Vec<RuntimeImport>, Box<RuleFinding>> {
    let tsconfig = TsConfig::default();
    let resolver = ImportResolver::new(&tsconfig);
    let mut seeds = BTreeSet::new();
    if let Some(entry) = published_entry(manifest.value) {
        seed_published_entry(dir, &entry, &resolver, &mut seeds);
    }
    if let Some(exports) = manifest.value.get("exports") {
        for file in all_files {
            let file = absolute_file(root, file);
            if !file.starts_with(dir) {
                continue;
            }
            let relative = file
                .strip_prefix(dir)
                .map(slash_relative)
                .unwrap_or_default();
            if relative.is_empty() || relative == "package.json" || relative.contains('*') {
                continue;
            }
            if is_script_module(&file)
                && ts_resolver::declarations::package_matches_runtime_export(exports, &relative)
            {
                seeds.insert(file);
            }
        }
    }
    seeds.extend(closure_aliases::include_seeds(
        dir,
        &resolver,
        manifest.aliases,
        manifest.include_children,
    ));
    let mut pending: VecDeque<PathBuf> = seeds.into_iter().collect();
    let mut seen = BTreeSet::new();
    let mut imports = Vec::new();
    while let Some(path) = pending.pop_front() {
        if !path.starts_with(dir) || !seen.insert(path.clone()) {
            continue;
        }
        if path
            .components()
            .any(|part| part.as_os_str() == "node_modules")
        {
            continue;
        }
        let file = relative_slash_path(root, &path);
        let source = sources.read_source_path(&path).map_err(|error| {
            Box::new(
                no_mistakes_core::codebase::rules::source_access::read_failure(
                    root,
                    &path,
                    super::RULE_ID,
                    &error,
                ),
            )
        })?;
        let collected =
            entry_imports::collect(&path, &source, own_package, &file, manifest.declared).map_err(
                |_| {
                    Box::new(manifest::unanalyzable(
                        root,
                        &path,
                        "cannot parse published entry",
                    ))
                },
            )?;
        let entry_imports::ModuleImports {
            imports: module_imports,
            relative,
        } = collected;
        for specifier in relative {
            let specifier = script_relative_specifier(&specifier);
            let Some(target_path) = resolver.resolve(specifier, &path) else {
                continue;
            };
            let target_path = ts_resolver::normalize_path(&target_path);
            if target_path.starts_with(dir) && is_script_module(&target_path) {
                pending.push_back(target_path);
            }
        }
        for mut import in module_imports {
            if closure_aliases::apply(
                root,
                dir,
                &resolver,
                &mut pending,
                &mut import,
                manifest,
                own_package,
            )? {
                imports.push(import);
            }
        }
    }
    Ok(imports)
}

fn seed_published_entry(
    dir: &Path,
    entry: &str,
    resolver: &ImportResolver<'_>,
    seeds: &mut BTreeSet<PathBuf>,
) {
    let path = entry_path(dir, entry);
    if is_script_module(&path) {
        seeds.insert(path);
        return;
    }
    if path.extension().is_some() {
        return;
    }
    let importer = dir.join("package.json");
    let specifier = entry_specifier(entry);
    match resolver.resolve(&specifier, &importer) {
        Some(target) => {
            let normalized = ts_resolver::normalize_path(&target);
            if is_script_module(&normalized) {
                seeds.insert(normalized);
            }
        }
        None => {
            if !non_script_entry_target_exists(&path) {
                seeds.insert(path);
            }
        }
    }
}

pub(super) fn non_script_entry_target_exists(path: &Path) -> bool {
    ["json", "node"]
        .iter()
        .any(|extension| path.with_extension(extension).is_file())
        || ["index.json", "index.node"]
            .iter()
            .any(|name| path.join(name).is_file())
}

pub(super) fn entry_specifier(entry: &str) -> String {
    if entry.starts_with("./") || entry.starts_with("../") || entry.starts_with('/') {
        entry.to_string()
    } else {
        format!("./{entry}")
    }
}

const SCRIPT_EXTENSIONS: &[&str] = &["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx"];

/// `.` and `..` are relative, but the shared resolver only treats `./` and `../` as relative.
fn script_relative_specifier(specifier: &str) -> &str {
    match specifier {
        "." => "./",
        ".." => "../",
        other => other,
    }
}

pub(super) fn is_script_module(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    SCRIPT_EXTENSIONS.contains(&extension)
}

fn absolute_file(root: &Path, path: &Path) -> PathBuf {
    ts_resolver::normalize_path(&no_mistakes_core::config::resolve(root, path))
}

fn slash_relative(path: &Path) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(path)
}
