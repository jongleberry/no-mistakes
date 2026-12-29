use std::path::{Path, PathBuf};

pub(super) fn resolve_input_file(root: &Path, raw: &Path) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, raw))
}

pub(super) fn relative_slash(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    no_mistakes_invocation::RepoPath::slash_portable_display(rel)
}
