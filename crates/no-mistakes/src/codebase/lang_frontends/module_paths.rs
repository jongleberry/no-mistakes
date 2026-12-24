//! The dotted module name a source file has inside its package.
use std::path::Path;

pub(crate) fn module_from_path(package_root: &Path, path: &Path) -> Option<String> {
    module_from_path_inner(package_root, path, false)
}

pub(crate) fn rust_module_from_path(package_root: &Path, path: &Path) -> Option<String> {
    module_from_path_inner(package_root, path, true)
}

fn module_from_path_inner(package_root: &Path, path: &Path, rust: bool) -> Option<String> {
    let rel = path.strip_prefix(package_root).ok()?;
    let mut parts: Vec<String> = rel
        .iter()
        .map(|part| no_mistakes_invocation::RepoPath::slash_os_display(Path::new(part)))
        .collect();
    if let Some(last) = parts.last_mut() {
        if let Some((stem, _)) = last.rsplit_once('.') {
            *last = stem.to_string();
        }
    }
    if parts
        .last()
        .is_some_and(|p| p == "__init__" || (rust && p == "mod"))
    {
        parts.pop();
    }
    if parts.is_empty() || (rust && parts.len() == 1 && matches!(parts[0].as_str(), "lib" | "main"))
    {
        return None;
    }
    Some(parts.join("."))
}
