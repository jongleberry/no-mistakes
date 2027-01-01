#[doc(hidden)]
pub use crate::codebase::playwright_facts::paths::relative_string;
pub(crate) use crate::codebase::playwright_facts::paths::{build_globset, slash_path};
use no_mistakes_rule_kernel::paths::without_dot_slash;
use std::path::{Path, PathBuf};

/// `build_globset` for `testInclude`, `testExclude`, `selectorInclude`,
/// `selectorExclude` and route coverage globs, which ignore a leading `./`.
#[doc(hidden)]
pub fn build_config_globset(patterns: &[String]) -> anyhow::Result<globset::GlobSet> {
    let patterns: Vec<String> = patterns
        .iter()
        .map(|pattern| without_dot_slash(pattern).to_owned())
        .collect();
    build_globset(&patterns)
}

#[doc(hidden)]
pub use crate::codebase::ts_source::VisiblePathSnapshot;

/// Collect visible files under `root`, applying Playwright's hardcoded
/// directory and symlink policies to the shared ignore-aware candidate list.
#[doc(hidden)]
pub fn walk_files_from_snapshot(root: &Path, snapshot: &VisiblePathSnapshot) -> Vec<PathBuf> {
    let visible_paths = snapshot.paths_for(root);
    let classifier = snapshot.classifier_for(root);
    let mut files = visible_matching_files(root, &visible_paths, |path| {
        classifier.classification_for(path)
    });
    files.sort();
    files
}

fn visible_matching_files(
    root: &Path,
    files: &[PathBuf],
    classify: impl Fn(&Path) -> Option<crate::codebase::ts_source::FileClassification>,
) -> Vec<PathBuf> {
    let normalized_root = crate::codebase::ts_resolver::normalize_path(root);
    files
        .iter()
        .filter(|path| {
            crate::codebase::ts_resolver::normalize_path(path)
                .strip_prefix(&normalized_root)
                .is_ok_and(|rel| !is_under_skipped_dir(rel))
        })
        // Mirrors `WalkDir`'s default (non-follow-symlink) `file_type().is_file()`
        // check: a symlink to a file is not itself a file entry.
        .filter(|path| {
            classify(path)
                .is_some_and(crate::codebase::ts_source::FileClassification::is_lexical_file)
        })
        .cloned()
        .collect()
}

/// True when any directory component of `rel` (a path relative to the walk
/// root) matches [`is_skipped_dir`], mirroring `WalkDir`'s `filter_entry`
/// pruning every entry beneath a skipped directory.
fn is_under_skipped_dir(rel: &Path) -> bool {
    rel.parent().is_some_and(|parent| {
        parent
            .components()
            .any(|component| is_skipped_dir(Path::new(component.as_os_str())))
    })
}

pub(crate) fn is_skipped_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            matches!(
                name,
                ".git" | "node_modules" | "target" | "dist" | "build" | "coverage" | "test-results"
            )
        })
}

pub(crate) use no_mistakes_playwright::url::absolutize;

pub(crate) fn read_source_text(
    path: &Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> std::io::Result<std::sync::Arc<str>> {
    crate::codebase::ts_source::SourceStore::read_prepared_or_open(sources, path)
        .map_err(|error| std::io::Error::new(error.kind(), error.to_string()))
}

pub(crate) fn read_snapshot_source(
    snapshot: &VisiblePathSnapshot,
    root: &Path,
    path: &Path,
) -> std::io::Result<std::sync::Arc<str>> {
    read_source_text(path, Some(snapshot.source_store_for(root).as_ref()))
}
