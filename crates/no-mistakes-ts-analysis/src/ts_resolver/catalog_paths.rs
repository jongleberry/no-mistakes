fn relative_path(base: &Path, path: &Path) -> Option<PathBuf> {
    let base = normalize_path(base);
    let path = normalize_path(path);
    if base.is_absolute() != path.is_absolute() {
        return None;
    }
    let base_components = base.components().collect::<Vec<_>>();
    let path_components = path.components().collect::<Vec<_>>();
    let common = base_components
        .iter()
        .zip(&path_components)
        .take_while(|(left, right)| left == right)
        .count();
    let mut relative = PathBuf::new();
    for _ in common..base_components.len() {
        relative.push("..");
    }
    for component in &path_components[common..] {
        relative.push(component.as_os_str());
    }
    Some(relative)
}

fn is_config_source(path: &Path, allow_js: bool) -> bool {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("ts" | "tsx" | "mts" | "cts") => true,
        Some("js" | "jsx" | "mjs" | "cjs") => allow_js,
        _ => false,
    }
}

fn empty_config(root: &Path) -> TsConfig {
    TsConfig { dir: root.to_path_buf(), paths: Vec::new(), paths_dir: root.to_path_buf(), base_url: None }
}

fn path_depth(path: &Path) -> usize {
    path.components().count()
}

fn real_path(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok().map(|path| normalize_path(&path))
}

fn project_config_candidate(root: &Path, is_visible: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let root = normalize_path(root);
    if root.extension() == Some(std::ffi::OsStr::new("json")) {
        return is_visible(&root).then_some(root);
    }
    for name in ["tsconfig.json", "jsconfig.json"] {
        let candidate = RepoPath::resolve_os_path(&root, name);
        if is_visible(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn root_project_config(dir: &Path) -> Option<PathBuf> {
    real_path(&dir.join("tsconfig.json")).or_else(|| real_path(&dir.join("jsconfig.json")))
}
