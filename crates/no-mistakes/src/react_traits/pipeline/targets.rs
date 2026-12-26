use super::glob::{default_patterns, expand_globs_from_files};
use crate::codebase::missing_paths::{not_a_file, unknown_paths};
use crate::codebase::ts_resolver::normalize_path;
use crate::react_traits::report::types::FileConfig;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Targets {
    pub(super) files: HashSet<PathBuf>,
    pub(super) directories: HashSet<PathBuf>,
    pub(super) patterns: Vec<String>,
}

const META: [char; 4] = ['*', '?', '[', '{'];

/// A literal route directory makes a plain leaf a path even if the directory
/// name would also compile as a character class. Keep ordinary missing paths
/// subject to the same Git check even when a parent is missing.
fn is_literal(target: &str, paths: &[PathBuf]) -> bool {
    !target.contains(META)
        || paths.iter().any(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| !name.contains(META))
                && path.parent().is_some_and(Path::is_dir)
        })
}

pub(super) fn validate(root: &Path, config: &FileConfig, targets: &[String]) -> Result<Targets> {
    let frontend =
        RepoPath::resolve_os_path(root, config.frontend_root.as_deref().unwrap_or("app"));
    let mut selected = Targets::default();
    let mut missing = Vec::new();
    for target in targets {
        let paths =
            [root, &frontend].map(|base| normalize_path(&RepoPath::resolve_os_path(base, target)));
        if let Some(path) = paths.iter().find(|path| path.exists()) {
            if path.is_dir() {
                selected.directories.insert(path.clone());
            } else {
                selected.files.insert(path.clone());
            }
        } else if is_literal(target, &paths) {
            missing.push((target, paths));
        } else {
            selected.patterns.push(target.clone());
        }
    }
    let paths = missing.iter().flat_map(|(_, paths)| paths.iter().cloned());
    let unknown = unknown_paths(root, paths, None)?;
    for (target, paths) in missing {
        if paths.iter().all(|path| unknown.contains(path)) {
            return Err(not_a_file(Path::new(target)));
        }
    }
    Ok(selected)
}

pub(super) fn discover(
    root: &Path,
    config: &FileConfig,
    targets: &[String],
    visible_paths: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let mut selected = validate(root, config, targets)?;
    if targets.is_empty() {
        selected.patterns = default_patterns();
    }
    // A frontend-relative literal already has an absolute path. Its match
    // says nothing about whether the patterns need the frontend fallback.
    let (mut files, matched_pattern) = expand_globs_from_files(root, &selected, visible_paths)?;
    if matched_pattern || (!files.is_empty() && selected.patterns.is_empty()) {
        return Ok(files);
    }
    let frontend = match super::resolve_frontend_root(root, config) {
        Err(_) if !files.is_empty() => return Ok(files),
        result => result?,
    };
    let (fallback, _) = expand_globs_from_files(&frontend, &selected, visible_paths)?;
    files.extend(fallback);
    files.sort();
    files.dedup();
    Ok(files)
}
