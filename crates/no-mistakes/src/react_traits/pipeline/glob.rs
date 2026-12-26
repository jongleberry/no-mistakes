use super::targets::Targets;
use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::path::{Path, PathBuf};

const EXTENSIONS: &[&str] = &["tsx", "ts", "jsx", "js", "mjs", "cjs"];

pub(super) fn default_patterns() -> Vec<String> {
    EXTENSIONS
        .iter()
        .map(|extension| format!("**/*.{extension}"))
        .collect()
}

pub(super) fn expand_globs_from_files(
    root: &Path,
    targets: &Targets,
    visible_paths: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    // VisiblePathSnapshot normalizes its returned candidates. Use the same
    // lexical form for prefix and glob matching without canonicalizing away a
    // caller-selected symlink root.
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let mut builder = GlobSetBuilder::new();
    for spelling in crate::cli::with_root_relative_spellings(&root, &targets.patterns) {
        builder.add(
            GlobBuilder::new(&spelling)
                .literal_separator(false)
                .build()?,
        );
    }
    let globset = builder.build()?;

    // Apply React-specific glob, extension, and skip-directory rules to the
    // caller's ignore-aware candidate list.
    let mut files = visible_matching_files(&root, visible_paths, targets, &globset);
    files.sort();
    Ok(files)
}

fn visible_matching_files(
    root: &Path,
    files: &[PathBuf],
    targets: &Targets,
    globset: &GlobSet,
) -> Vec<PathBuf> {
    files
        .iter()
        .filter_map(|path| {
            let path = crate::codebase::ts_source::normalize_discovery_path(path);
            let matches = path.strip_prefix(root).is_ok_and(|rel| {
                !is_under_skip_dir(rel)
                    && has_matching_extension(rel)
                    && (targets.files.contains(&path)
                        || globset.is_match(rel)
                        || (!targets.directories.is_empty()
                            && path
                                .ancestors()
                                .any(|dir| targets.directories.contains(dir))))
            });
            matches.then_some(path)
        })
        .collect()
}

/// True when any directory component of `rel` (a path relative to the walk
/// root) matches [`is_skip_dir`], mirroring `WalkDir`'s `filter_entry`
/// pruning every entry beneath a skipped directory.
fn is_under_skip_dir(rel: &Path) -> bool {
    rel.parent().is_some_and(|parent| {
        parent
            .components()
            .any(|component| is_skip_dir(Path::new(component.as_os_str())))
    })
}

fn has_matching_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| EXTENSIONS.contains(&ext))
}

fn is_skip_dir(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        n.starts_with('.') || matches!(n, "node_modules" | "target" | "dist" | "build" | "coverage")
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
