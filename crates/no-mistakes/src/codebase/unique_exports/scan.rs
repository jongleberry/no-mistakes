use super::{SourceFile, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{
    has_disable_file_comment, relative_slash_path, SourceDisableComments, SourceStore,
    TS_JS_EXTENSIONS,
};
use crate::codebase::ts_symbols::FileSymbols;
use anyhow::Result;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
pub(super) mod test_support;

pub(super) fn filter_source_files(files: &[PathBuf]) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| TS_JS_EXTENSIONS.contains(&ext))
        })
        .cloned()
        .collect()
}

pub(super) fn collect_source_files_from_facts_with_sources(
    root: &Path,
    files: &[PathBuf],
    shared: &crate::codebase::check_facts::CheckFactMap,
    defer_suppression: bool,
    sources: Option<&SourceStore>,
    session: &AnalysisSession,
    remix_roots: &[PathBuf],
) -> Result<Vec<SourceFile>> {
    let nextjs_projects = NextJsProjectLookup::with_sources(root, files, shared.files(), sources);
    let source_files: Vec<Result<SourceFile>> = files
        .par_iter()
        .map(|path| {
            let Some(facts) = shared.ts.get(path) else {
                anyhow::bail!("missing shared facts for {}", path.display());
            };
            let Some(source) = facts.source.clone() else {
                anyhow::bail!("missing source facts for {}", path.display());
            };
            let disabled = has_disable_file_comment(&source, RULE_ID);
            let symbols = if let Some(error) = &facts.parse_error {
                return Err(crate::codebase::check_outcome::CheckInputFailure::source(
                    path,
                    no_mistakes_ts_facts::syntax_error::located(path.display(), error),
                )
                .into());
            } else {
                let Some(symbols) = facts.symbols.clone() else {
                    anyhow::bail!("missing symbol facts for {}", path.display());
                };
                symbols
            };
            Ok(SourceFile {
                path: normalize_path(path),
                rel: relative_slash_path(root, path),
                disabled_lines: disabled_lines(path, &source, &symbols, sources, session),
                disabled,
                defer_suppression,
                nextjs_rel: nextjs_projects.app_rel(path),
                is_remix_route_module: super::remix::is_route_module(path, remix_roots),
                symbols: super::forms::with_forwarded_imports(symbols),
                uncounted: HashSet::new(),
            })
        })
        .collect();
    // Merge in input order so the first source error remains deterministic.
    source_files.into_iter().collect()
}

/// The export lines that a comment suppresses, from the list that `check` filters and
/// audits with. A suppressed export must not make another file's export a duplicate.
pub(super) fn disabled_lines(
    path: &Path,
    source: &Arc<str>,
    symbols: &FileSymbols,
    sources: Option<&SourceStore>,
    session: &AnalysisSession,
) -> BTreeSet<u32> {
    if !source.contains("no-mistakes-disable-") {
        return BTreeSet::new();
    }
    let lines = symbols.exports.iter().map(|export| export.line);
    match sources.and_then(|sources| sources.suppressions_for_path(path)) {
        Some(comments) => comments.disabled_lines(RULE_ID, lines, session),
        None => SourceDisableComments::for_text(Arc::clone(source), path.to_path_buf())
            .disabled_lines(RULE_ID, lines, session),
    }
}

/// The nearest Next.js app root of each folder, `None` outside a Next.js project.
pub(super) struct NextJsProjectLookup {
    directories: HashMap<PathBuf, Option<PathBuf>>,
}

impl NextJsProjectLookup {
    pub(super) fn with_sources(
        root: &Path,
        files: &[PathBuf],
        visible_files: &[PathBuf],
        sources: Option<&crate::codebase::ts_source::SourceStore>,
    ) -> Self {
        let root = normalize_path(root);
        let visible_files = visible_files
            .iter()
            .map(|path| normalize_path(path))
            .collect::<HashSet<_>>();
        let configs = visible_files
            .iter()
            .filter(|path| {
                let name = path.file_name().and_then(|name| name.to_str());
                name.is_some_and(super::nextjs::is_next_config)
            })
            .filter_map(|path| path.parent().map(Path::to_path_buf))
            .collect::<HashSet<_>>();
        let mut directories = HashSet::from([root.clone()]);
        for path in files {
            let mut current = path
                .parent()
                .map(normalize_path)
                .unwrap_or_else(|| root.clone());
            loop {
                directories.insert(current.clone());
                if current == root || !current.pop() {
                    break;
                }
            }
        }

        let mut sorted: Vec<_> = directories.into_iter().collect();
        sorted.sort_by_key(|path| path.components().count());
        let mut directories = HashMap::new();
        for directory in sorted {
            let parent_root: Option<PathBuf> = directory
                .parent()
                .and_then(|parent| directories.get(&normalize_path(parent)))
                .cloned()
                .flatten();
            let manifest = normalize_path(&directory.join("package.json"));
            // A workspace can declare `next` once, above apps that each have a config.
            let is_root = (parent_root.is_some() && configs.contains(&directory))
                || (visible_files.contains(&manifest)
                    && package_json_has_next_from(&manifest, sources));
            let app_root = is_root.then(|| directory.clone()).or(parent_root);
            directories.insert(directory, app_root);
        }
        Self { directories }
    }

    pub(super) fn app_rel(&self, path: &Path) -> Option<String> {
        let path = normalize_path(path);
        let root = self.directories.get(path.parent()?)?.as_ref()?;
        Some(relative_slash_path(root, &path))
    }
}

pub(super) fn package_json_has_next_from(
    path: &Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> bool {
    let Some(package_json) =
        crate::codebase::ts_source::SourceStore::parse_json_optional(sources, path)
    else {
        return false;
    };
    for field in ["dependencies", "devDependencies", "peerDependencies"] {
        let Some(dependencies) = package_json.get(field).and_then(|value| value.as_object()) else {
            continue;
        };
        if !dependencies.contains_key("next") {
            continue;
        }
        return true;
    }
    false
}

pub(super) fn sorted_paths<'a>(paths: impl Iterator<Item = &'a PathBuf>) -> Vec<&'a PathBuf> {
    let mut paths: Vec<_> = paths.collect();
    paths.sort();
    paths
}
