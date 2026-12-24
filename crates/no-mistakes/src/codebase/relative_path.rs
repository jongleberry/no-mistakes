use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

/// The slash path that leads from the directory `from` to `to`, `.` when they
/// are the same. Both paths must already be normalized.
pub(crate) fn relative_path_between(from: &Path, to: &Path) -> String {
    let from_parts: Vec<_> = from.components().collect();
    let to_parts: Vec<_> = to.components().collect();
    let common = from_parts
        .iter()
        .zip(&to_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut rel = PathBuf::new();
    for _ in common..from_parts.len() {
        rel.push("..");
    }
    for part in &to_parts[common..] {
        rel.push(part.as_os_str());
    }
    if rel.as_os_str().is_empty() {
        ".".to_string()
    } else {
        RepoPath::slash_portable_display(&rel)
    }
}
