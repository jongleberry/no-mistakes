use std::path::{Path, PathBuf};

/// Resolve `.` and `..` components without touching the filesystem.
pub fn normalize_path(path: &Path) -> PathBuf {
    no_mistakes_invocation::platform::path::normalize_os_path(path)
}
