use std::path::{Path, PathBuf};

/// Resolve a file path token against `cwd ?? config_dir ?? root`.
pub(super) fn resolve_entry_file(
    token: &str,
    cwd: Option<&str>,
    file_path: &Path,
    root: &Path,
    visible_files: Option<&dyn crate::ts_resolver::VisiblePathLookup>,
    mut missing: impl FnMut(&Path),
) -> Option<PathBuf> {
    let base = if let Some(cwd) = cwd {
        no_mistakes_invocation::RepoPath::resolve_os_path(root, cwd)
    } else {
        let fallback = root.to_path_buf();
        file_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or(fallback)
    };

    let candidate = crate::ts_resolver::normalize_path(&base.join(token));
    if path_is_visible_file(&candidate, visible_files) {
        return Some(candidate);
    }

    // Also try relative to root
    let root_candidate = crate::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(root, token),
    );
    missing(&candidate);
    if candidate == root_candidate {
        return None;
    }
    if path_is_visible_file(&root_candidate, visible_files) {
        return Some(root_candidate);
    }

    missing(&root_candidate);
    None
}

fn path_is_visible_file(
    path: &Path,
    visible_files: Option<&dyn crate::ts_resolver::VisiblePathLookup>,
) -> bool {
    visible_files.map_or_else(
        || path.is_file(),
        |visible| visible.contains_visible(&crate::ts_resolver::normalize_path(path)),
    )
}

/// Whether a command word has the shape of a path: a dot or a slash, and no
/// flag or URL.
pub fn looks_like_file_path(token: &str) -> bool {
    let has_file_shape = token.contains('.') || token.contains('/');
    let is_flag = token.starts_with('-');
    let is_url = token.starts_with("http");
    has_file_shape && !is_flag && !is_url
}

/// Whether `token` names a file with a script extension (not a bare extension
/// such as `.ts` or a comma-separated list such as `.js,.jsx`).
pub(super) fn has_script_extension(token: &str) -> bool {
    if token.contains(',') {
        return false;
    }
    let Some((stem, ext)) = token.rsplit_once('.') else {
        return false;
    };
    if stem.is_empty() || stem.ends_with('/') {
        return false;
    }
    matches!(
        ext,
        "js" | "mjs"
            | "cjs"
            | "ts"
            | "mts"
            | "cts"
            | "jsx"
            | "tsx"
            | "sh"
            | "bash"
            | "zsh"
            | "py"
            | "rb"
            | "pl"
    )
}
