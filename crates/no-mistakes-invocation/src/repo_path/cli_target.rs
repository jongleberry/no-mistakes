//! OS resolution for user-supplied CLI target paths.

use std::path::{Path, PathBuf};

/// Resolve `raw` against `root` while leaving `..` components for the filesystem.
///
/// Unlike [`RepoPath`](super::RepoPath), this preserves symlink traversal order for
/// existing CLI targets such as `link/../file`; `\` remains a portable separator.
#[must_use]
pub fn resolve_cli_target_os_path(root: &Path, raw: &str) -> PathBuf {
    root.join(raw.replace('\\', std::path::MAIN_SEPARATOR_STR))
}
