use super::glob::{expand_globs_from_files, targets_or_default};
use crate::codebase::missing_paths::{not_a_file, unknown_paths};
use crate::codebase::ts_resolver::normalize_path;
use crate::react_traits::report::types::FileConfig;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

/// Explicit files may use either base. Check each literal independently so a
/// matching sibling or a broad glob cannot hide a misspelling.
pub(super) fn validate(root: &Path, config: &FileConfig, targets: &[String]) -> Result<()> {
    let literals = targets
        .iter()
        .filter(|target| !target.contains(['*', '?', '[', '{']));
    let raw_frontend = config.frontend_root.as_deref().unwrap_or("app");
    let frontend = RepoPath::resolve_os_path(root, raw_frontend);
    let candidates = literals.map(|target| {
        let at_root = normalize_path(&RepoPath::resolve_os_path(root, target));
        let at_frontend = normalize_path(&RepoPath::resolve_os_path(&frontend, target));
        (target, [at_root, at_frontend])
    });
    let paths = candidates.clone().flat_map(|(_, paths)| paths);
    let unknown = unknown_paths(root, paths, None)?;
    for (target, paths) in candidates {
        if paths.iter().all(|path| unknown.contains(path)) {
            return Err(not_a_file(Path::new(target)));
        }
    }
    Ok(())
}

pub(super) fn discover(
    root: &Path,
    config: &FileConfig,
    targets: &[String],
    visible_paths: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    validate(root, config, targets)?;
    let patterns = targets_or_default(targets);
    let from_root = expand_globs_from_files(root, &patterns, visible_paths)?;
    if !from_root.is_empty() {
        return Ok(from_root);
    }
    let frontend = super::resolve_frontend_root(root, config)?;
    expand_globs_from_files(&frontend, &patterns, visible_paths)
}
