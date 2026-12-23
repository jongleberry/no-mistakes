fn visible_real_paths(
    paths: &[PathBuf],
    canonicalize: impl Fn(&Path) -> Option<PathBuf> + Sync,
) -> BTreeSet<PathBuf> {
    if paths.len() < 128 || rayon::current_num_threads() == 1 {
        return paths.iter().filter_map(|path| canonicalize(path)).collect();
    }
    // Rayon extends BTreeSet with incremental inserts; collect a Vec first so
    // the standard iterator can sort once and bulk-build the final tree.
    paths
        .par_iter()
        .filter_map(|path| canonicalize(path))
        .collect::<Vec<_>>()
        .into_iter()
        .collect()
}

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

fn visible_project_config_paths<'a>(visible: impl IntoIterator<Item = &'a PathBuf>) -> Vec<PathBuf> {
    let mut tsconfig_dirs = BTreeSet::new();
    let mut configs = BTreeSet::new();
    for path in visible {
        match path.file_name().and_then(|name| name.to_str()) {
            Some("tsconfig.json") => {
                if let Some(dir) = path.parent() {
                    tsconfig_dirs.insert(dir);
                }
                configs.insert(path);
            }
            Some("jsconfig.json") => {
                configs.insert(path);
            }
            _ => {}
        }
    }
    configs
        .into_iter()
        .filter(|path| {
            path.file_name() == Some(std::ffi::OsStr::new("tsconfig.json"))
                || !path.parent().is_some_and(|dir| tsconfig_dirs.contains(dir))
        })
        .cloned()
        .collect()
}

fn root_project_config(dir: &Path) -> Option<PathBuf> {
    real_path(&dir.join("tsconfig.json")).or_else(|| real_path(&dir.join("jsconfig.json")))
}

impl CatalogBuilder<'_> {
    fn rooted_candidates(&self) -> BTreeSet<PathBuf> {
        let mut paths = BTreeSet::new();
        for root in &self.candidate_roots {
            let candidate = if self.covering_ownership {
                project_config_candidate(root, |path| self.is_visible(path))
            } else {
                project_config_candidate(root, |path| self.visible.contains(path))
            };
            if let Some(candidate) = candidate {
                paths.insert(candidate);
            }
        }
        paths
    }

    fn discovery_only_configs(&self) -> BTreeSet<PathBuf> {
        if !self.covering_ownership {
            return BTreeSet::new();
        }
        let rooted = self.rooted_candidates();
        let rooted_real = rooted.iter().filter_map(|path| real_path(path)).collect::<BTreeSet<_>>();
        visible_project_config_paths(self.visible.iter())
            .into_iter()
            .filter(|path| {
                !rooted.contains(path)
                    && real_path(path).is_none_or(|real| !rooted_real.contains(&real))
            })
            .collect()
    }

    // Direct candidate roots seed ownership; with `covering_ownership`, so do
    // primary configs in the visible inventory. Sibling `tsconfig.*.json` files
    // are auxiliary until a project reference selects them. Explicit callers use
    // the forced catalog to deliberately select a non-primary config.
    #[doc(hidden)]
    pub fn candidates(&self) -> Vec<PathBuf> {
        let mut paths = self.rooted_candidates();
        if self.covering_ownership {
            paths.extend(visible_project_config_paths(self.visible.iter()));
        }
        paths.into_iter().collect()
    }

    fn is_visible(&self, path: &Path) -> bool {
        if self.visible.contains(path) {
            return true;
        }
        // Only a path that is its own real path can be the target of a visible
        // symlink. Most misses do not exist, so they never canonicalize the inventory.
        real_path(path).is_some_and(|real| real == path) && self.visible_real().contains(path)
    }

    fn visible_real(&self) -> &BTreeSet<PathBuf> {
        self.visible_real
            .get_or_init(|| visible_real_paths(self.visible_paths, real_path))
    }
}
