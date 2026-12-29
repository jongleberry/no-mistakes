use std::path::{Component, Path, PathBuf};

/// Normalize `path` for lookup/display without lexically collapsing `..` across
/// a symlinked directory. When `..` pops a symlink, canonicalize via the OS (or
/// preserve `..` if the target does not exist).
pub fn resolve_path_preserving_symlinks(path: &Path) -> PathBuf {
    if !path.components().any(|c| matches!(c, Component::ParentDir)) {
        return super::normalize_discovery_path(path);
    }
    if parent_dir_crosses_symlink(path) {
        return std::fs::canonicalize(path).unwrap_or_else(|_| strip_cur_dir(path));
    }
    super::normalize_discovery_path(path)
}

fn parent_dir_crosses_symlink(path: &Path) -> bool {
    let mut prefix = PathBuf::new();
    let mut is_symlink_stack = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => {
                prefix.push(part);
                let is_link = std::fs::symlink_metadata(&prefix)
                    .is_ok_and(|meta| meta.file_type().is_symlink());
                is_symlink_stack.push(is_link);
            }
            Component::ParentDir => {
                if is_symlink_stack.pop().unwrap_or(false) {
                    return true;
                }
                prefix.push(component.as_os_str());
            }
            other => prefix.push(other.as_os_str()),
        }
    }
    false
}

fn strip_cur_dir(path: &Path) -> PathBuf {
    path.components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect()
}
