use rayon::prelude::*;

#[doc(hidden)]
pub struct CatalogBuilder<'a> {
    root: PathBuf,
    root_real: PathBuf,
    visible: crate::fx::PathSet,
    visible_paths: &'a [PathBuf],
    visible_real: std::cell::OnceCell<BTreeSet<PathBuf>>,
    candidate_roots: Vec<PathBuf>,
    sources: Option<&'a dyn crate::source_access::SourceAccess>,
    // Parsed configs retain lexical paths because they define relative TypeScript semantics.
    states: BTreeMap<PathBuf, Result<EffectiveConfig, String>>,
    // Canonical identities only guard recursive extends cycles across symlink spellings.
    loading: HashSet<PathBuf>,
    diagnostics: BTreeSet<TsConfigDiagnostic>,
    broken_dirs: BTreeSet<PathBuf>,
    covering_ownership: bool,
}

impl<'a> CatalogBuilder<'a> {
    #[doc(hidden)]
    pub fn new(
        root: &Path,
        candidate_roots: &[PathBuf],
        visible_paths: &'a [PathBuf],
        sources: Option<&'a dyn crate::source_access::SourceAccess>,
        workspace: Option<&'a crate::workspace_resolution::IndexedWorkspaceMap>,
    ) -> Self {
        let root = normalize_path(root);
        let root_real = real_path(&root).unwrap_or(root.clone());
        let mut candidate_roots = if candidate_roots.is_empty() {
            vec![root.clone()]
        } else {
            candidate_roots.iter().map(|path| normalize_path(path)).collect()
        };
        // Prepared callers pass their request-owned workspace so manifest
        // parsing is shared. Without a prepared workspace, package-root
        // discovery delegates to registered analysis hooks (no-op when hooks
        // are unregistered; `no-mistakes` registers them at load time).
        let workspace_roots: Option<Vec<PathBuf>> = workspace
            .map(|workspace| {
                workspace
                    .packages
                    .iter()
                    .map(|package| normalize_path(&package.dir))
                    .collect::<Vec<_>>()
            })
            .or_else(|| {
                crate::hooks::load_workspace_from_files(&root, visible_paths).map(|workspace| {
                    workspace
                        .packages
                        .into_iter()
                        .map(|package| normalize_path(&package.dir))
                        .collect::<Vec<_>>()
                })
            });
        if let Some(workspace_roots) = workspace_roots {
            candidate_roots.extend(workspace_roots);
        }
        candidate_roots.sort();
        candidate_roots.dedup();
        Self {
            root,
            root_real,
            visible: if visible_paths.len() < 128 || rayon::current_num_threads() == 1 {
                visible_paths.iter().map(|path| normalize_path(path)).collect()
            } else {
                visible_paths
                    .par_iter()
                    .map(|path| normalize_path(path))
                    .collect::<Vec<_>>()
                    .into_iter()
                    .collect()
            },
            visible_paths,
            visible_real: std::cell::OnceCell::new(),
            candidate_roots,
            sources,
            states: BTreeMap::new(),
            loading: HashSet::new(),
            diagnostics: BTreeSet::new(),
            broken_dirs: BTreeSet::new(),
            covering_ownership: false,
        }
    }

    /// Opt into nearest-covering ownership across every valid visible primary
    /// config. The default catalog keeps the legacy rooted projection used by
    /// rule evaluators; dependency traversal and test planning opt in.
    #[doc(hidden)]
    pub fn with_visible_covering_ownership(mut self) -> Self {
        self.covering_ownership = true;
        self
    }

    #[doc(hidden)]
    pub fn build(mut self) -> TsConfigCatalog {
        let discovery_only = self.discovery_only_configs();
        // References are appended to the end and therefore run before these
        // scan candidates; a root-referenced config must not first load as scan-only.
        let mut pending = discovery_only
            .iter()
            .chain(self.rooted_candidates().iter())
            .cloned()
            .collect::<Vec<_>>();
        let seeded_configs = pending.iter().cloned().collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        let mut referenced_configs = BTreeSet::new();
        let mut configs = Vec::new();
        while let Some(path) = pending.pop() {
            let path = normalize_path(&path);
            let scan_only = discovery_only.contains(&path) && !referenced_configs.contains(&path);
            let identity = match real_path(&path) {
                Some(path) => path,
                None => {
                    if !scan_only {
                        self.invalid_config(&path, "config file does not exist or cannot be canonicalized".to_string());
                    }
                    continue;
                }
            };
            // Initial root and visible-scan candidates own their lexical aliases.
            // Non-seeded references still collapse by real path to bound cycles.
            let key = if seeded_configs.contains(&path) { path.clone() } else { identity };
            if seen.contains(&key) {
                continue;
            }
            let dir = match path.parent() {
                Some(parent) => parent.to_path_buf(),
                None => self.root.clone(),
            };
            let diagnostics_before = scan_only.then(|| self.diagnostics.clone());
            let effective = match self.load_effective(&path) {
                Ok(effective) => effective,
                Err(error) => {
                    if scan_only {
                        self.diagnostics = diagnostics_before.unwrap_or_default();
                    } else {
                        seen.insert(key);
                        self.invalid_config(&path, error);
                        self.broken_dirs
                            .insert(real_path(&dir).unwrap_or(dir));
                    }
                    continue;
                }
            };
            seen.insert(key);
            self.queue_references(&path, &effective.references, &mut referenced_configs, &mut pending);
            configs.push(CatalogConfig::automatic(path.clone(), effective, scan_only));
        }
        // A scan-discovered config can be referenced by another scan config
        // after it has loaded. Project-reference ownership is not ordering-dependent.
        for config in &mut configs {
            if referenced_configs.contains(&config.path) {
                config.ancestor_only = false;
            }
        }
        configs.sort_by(|left, right| left.path.cmp(&right.path));
        let extended_configs = configs
            .iter()
            .flat_map(|config| config.identity.iter().filter(|identity| *identity != &config.path).cloned())
            .collect::<BTreeSet<_>>();
        configs.retain(|config| {
            !extended_configs.contains(&config.path)
                || seeded_configs.contains(&config.path)
                || referenced_configs.contains(&config.path)
        });
        let indexes = ownership_indexes(&configs);
        TsConfigCatalog {
            configs,
            ownership_by_dir: indexes.ownership_by_dir,
            fallback_by_dir: indexes.fallback_by_dir,
            unrestricted_ownership: indexes.unrestricted_ownership,
            broken_dirs: self.broken_dirs.into_iter().collect(),
            empty: empty_config(&self.root),
            forced: false,
            covering_ownership: self.covering_ownership,
            build_diagnostics: self.diagnostics,
            diagnostics: Mutex::new(BTreeSet::new()),
            runtime_diagnostics_gate: Mutex::new(()),
        }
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
