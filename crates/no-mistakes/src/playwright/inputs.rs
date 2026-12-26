use crate::codebase::missing_paths::{not_a_file, unknown_paths};
use crate::codebase::ts_resolver::normalize_path;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

/// Validate explicit filters against disk and Git, independently of whether
/// the selected app has an edge for them.
pub fn validate_files(root: &Path, files: &[PathBuf]) -> Result<()> {
    let paths = files
        .iter()
        .map(|file| normalize_path(&RepoPath::resolve_native_path(root, file)));
    let unknown = unknown_paths(root, paths.clone(), None)?;
    for (raw, path) in files.iter().zip(paths) {
        if unknown.contains(&path) {
            return Err(not_a_file(raw));
        }
    }
    Ok(())
}
