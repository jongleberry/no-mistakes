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

// Resolve literal parent steps before glob matching. Otherwise a recursive
// wildcard can consume extra ".." components and leave the selected tree.
fn glob_base<'a>(base: &Path, mut pattern: &'a str) -> (PathBuf, &'a str) {
    let mut root = normalize_path(base);
    while let Some(rest) = pattern.strip_prefix("../") {
        root.pop();
        pattern = rest.trim_start_matches("./");
    }
    (root, pattern)
}

impl GlobRule {
    fn new(base: &Path, value: &str) -> Option<Self> {
        let value = RepoPath::slash_portable_display(Path::new(value));
        let value = value.trim_start_matches("./");
        let absolute = Path::new(value).is_absolute();
        // TypeScript treats `include: ["."]` as the configuration directory,
        // not as a literal entry that excludes every descendant source file.
        let value = if value.is_empty() || value == "." {
            "**/*".to_string()
        } else {
            value.to_string()
        };
        // TypeScript infers a directory from the last component. A wildcard
        // in a parent selects directories without limiting their descendants.
        let last = value.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        let value = if !last.contains(['*', '?', '['])
            && Path::new(&value).extension().is_none()
        {
            format!("{}/**", value.trim_end_matches('/'))
        } else {
            value
        };
        let (base, pattern) = glob_base(base, &value);
        let glob = GlobBuilder::new(pattern).literal_separator(true).build().ok()?;
        Some(Self { base, matcher: glob.compile_matcher(), absolute })
    }

    fn matches(&self, path: &Path) -> bool {
        let path = normalize_os_path_cow(path);
        if self.absolute {
            return self.matcher.is_match(path.as_ref());
        }
        strip_normalized_os_path_prefix(path.as_ref(), &self.base)
            .is_some_and(|relative| self.matcher.is_match(relative))
    }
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
    // Direct candidate roots seed ownership; with `covering_ownership`, so do
    // primary configs in the visible inventory. Sibling `tsconfig.*.json` files
    // are auxiliary until a project reference selects them. Explicit callers use
    // the forced catalog to deliberately select a non-primary config.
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

    fn is_visible(&self, path: &Path) -> bool {
        if self.reference_visibility.unwrap_or(&self.visible).contains(path) {
            return true;
        }
        if let Some(sources) = self.sources.filter(|s| s.has_directory_links()) {
            if sources
                .project_linked_path(path)
                .is_some_and(|target| self.visible.contains(&target))
            {
                return true;
            }
        }
        // Only a path that is its own real path can be the target of a visible
        // symlink. Most misses do not exist, so they never canonicalize the inventory.
        real_path(path).is_some_and(|real| real == path) && self.visible_real().contains(path)
    }

    fn visible_real(&self) -> &BTreeSet<PathBuf> {
        self.visible_real
            .get_or_init(|| match self.reference_visibility {
                Some(paths) => paths.iter().filter_map(|path| real_path(path)).collect(),
                None => visible_real_paths(self.visible_paths, real_path),
            })
    }
}
