pub fn try_resolve(path: &Path) -> Option<PathBuf> {
    try_resolve_inner(path, None)
}

fn try_resolve_from_visible(path: &Path, visible_files: &dyn VisiblePathLookup) -> Option<PathBuf> {
    try_resolve_inner(path, Some(visible_files))
}

fn try_resolve_inner(
    path: &Path,
    visible_files: Option<&dyn VisiblePathLookup>,
) -> Option<PathBuf> {
    try_resolve_matching(
        path,
        |path| visible_files.is_some() || path.is_dir(),
        |candidate| workspace_path_is_file(candidate, visible_files),
    )
}

fn try_resolve_matching(
    path: &Path,
    check_index: impl FnOnce(&Path) -> bool,
    mut accepts: impl FnMut(&Path) -> bool,
) -> Option<PathBuf> {
    let path = normalize_path(path);
    if accepts(&path) {
        return Some(path);
    }
    // Workspace exports may name the JavaScript emitted by an unbuilt package.
    // Keep the literal target first, as for relative imports.
    if let Some(extension) = path.extension().and_then(|ext| ext.to_str()) {
        for suffix in crate::ts_resolver::emitted_source_candidates(extension) {
            let source = path.with_extension(&suffix[1..]);
            if accepts(&source) {
                return Some(source);
            }
        }
    }
    // Try appending TS extensions if no extension present.
    for ext in &[".mts", ".ts", ".tsx", ".mjs", ".js", ".jsx"] {
        let mut candidate = path.as_os_str().to_os_string();
        candidate.push(ext);
        let candidate = PathBuf::from(candidate);
        if accepts(&candidate) {
            return Some(candidate);
        }
    }
    if check_index(&path) {
        for name in &[
            "index.mts",
            "index.ts",
            "index.tsx",
            "index.mjs",
            "index.js",
            "index.jsx",
        ] {
            let candidate = path.join(name);
            if accepts(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn workspace_path_is_file(path: &Path, visible_files: Option<&dyn VisiblePathLookup>) -> bool {
    visible_files.map_or_else(
        || path.is_file(),
        |visible| visible.contains_visible(&normalize_path(path)),
    )
}

pub fn resolve_workspace_path(
    path: &Path,
    visible_files: Option<&dyn VisiblePathLookup>,
) -> Option<PathBuf> {
    match visible_files {
        Some(visible) => try_resolve_from_visible(path, visible),
        None => try_resolve(path),
    }
}

pub fn resolve_require_workspace_path(
    path: &Path,
    visible_files: Option<&dyn VisiblePathLookup>,
) -> Option<PathBuf> {
    let path = normalize_path(path);
    let accepts = |candidate: &Path| workspace_path_is_file(candidate, visible_files);
    if accepts(&path) {
        return Some(path);
    }
    for ext in &[".js", ".json", ".node"] {
        let mut candidate = path.as_os_str().to_os_string();
        candidate.push(ext);
        let candidate = PathBuf::from(candidate);
        if accepts(&candidate) {
            return Some(candidate);
        }
    }
    for name in &["index.js", "index.json", "index.node"] {
        let candidate = path.join(name);
        if accepts(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn resolve_exact_workspace_path(
    path: &Path,
    visible_files: Option<&dyn VisiblePathLookup>,
) -> Option<PathBuf> {
    let path = normalize_path(path);
    workspace_path_is_file(&path, visible_files).then_some(path)
}
