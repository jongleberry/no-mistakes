use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Use configured Python package directories and their src layouts. An
/// __init__.py makes a directory part of the dotted package name.
pub(super) fn import_roots(root: &Path, packages: &[String], files: &[PathBuf]) -> Vec<PathBuf> {
    if packages.is_empty() {
        return Vec::new();
    }
    let regular: BTreeSet<_> = files
        .iter()
        .filter(|p| p.ends_with("__init__.py"))
        .filter_map(|p| p.parent())
        .collect();
    let mut roots = Vec::new();
    for package in packages {
        let Ok(package) = RepoPath::parse(package) else {
            continue;
        };
        let dir = package.to_os_path(root);
        if regular.contains(dir.as_path()) {
            let mut top = dir.as_path();
            while let Some(parent) = top.parent().filter(|p| regular.contains(p)) {
                top = parent;
            }
            if let Some(parent) = top.parent().filter(|p| p.starts_with(root)) {
                roots.push(parent.to_path_buf());
            }
        } else {
            let Ok(src) = package.join("src") else {
                continue;
            };
            let src = src.to_os_path(root);
            if !regular.contains(src.as_path()) {
                roots.push(src);
            }
            roots.push(dir);
        }
    }
    roots.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    roots
}
