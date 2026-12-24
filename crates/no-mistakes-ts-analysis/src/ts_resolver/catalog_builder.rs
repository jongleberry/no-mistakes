use rayon::prelude::*;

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
    by_folder: ByConfigFolder,
    // Canonical identities only guard recursive extends cycles across symlink spellings.
    loading: HashSet<PathBuf>,
    diagnostics: BTreeSet<TsConfigDiagnostic>,
    broken_dirs: BTreeSet<PathBuf>,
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
            by_folder: ByConfigFolder::default(),
            loading: HashSet::new(),
            diagnostics: BTreeSet::new(),
            broken_dirs: BTreeSet::new(),
        }
    }

    #[doc(hidden)]
    pub fn build(mut self) -> TsConfigCatalog {
        let mut pending = self.candidates();
        let seeded_configs = self.seeded_configs();
        let mut seen = BTreeSet::new();
        let mut referenced_configs = BTreeSet::new();
        let mut configs = Vec::new();
        while let Some(path) = pending.pop() {
            let path = normalize_path(&path);
            let identity = match real_path(&path) {
                Some(path) => path,
                None => {
                    self.invalid_config(&path, "config file does not exist or cannot be canonicalized".to_string());
                    continue;
                }
            };
            // Each explicit root owns its lexical aliases. Non-seeded
            // references still collapse by real path to bound cycles.
            let key = if seeded_configs.contains(&path) { path.clone() } else { identity };
            if !seen.insert(key) {
                continue;
            }
            let dir = match path.parent() {
                Some(parent) => parent.to_path_buf(),
                None => self.root.clone(),
            };
            let effective = match self.load_effective(&path) {
                Ok(effective) => effective,
                Err(error) => {
                    self.invalid_config(&path, error);
                    self.broken_dirs
                        .insert(real_path(&dir).unwrap_or(dir));
                    continue;
                }
            };
            self.queue_references(&path, &effective.references, &mut referenced_configs, &mut pending);
            configs.push(CatalogConfig::automatic(path.clone(), effective));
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
        TsConfigCatalog {
            configs,
            broken_dirs: self.broken_dirs.into_iter().collect(),
            empty: empty_config(&self.root),
            forced: false,
            build_diagnostics: self.diagnostics,
            diagnostics: Mutex::new(BTreeSet::new()),
            runtime_diagnostics_gate: Mutex::new(()),
        }
    }

    #[doc(hidden)]
    pub fn candidates(&self) -> Vec<PathBuf> {
        let mut paths = BTreeSet::new();
        for root in &self.candidate_roots {
            if let Some(candidate) = project_config_candidate(root, |path| self.visible.contains(path)) {
                paths.insert(candidate);
            }
        }
        paths.into_iter().collect()
    }

    // Only direct candidate roots seed ownership. An automatic directory root
    // selects its primary `tsconfig.json` (or `jsconfig.json` when absent);
    // sibling `tsconfig.*.json` files are auxiliary until a project reference
    // selects them. Explicit callers use the forced catalog to deliberately
    // select a non-primary config.
    fn seeded_configs(&self) -> BTreeSet<PathBuf> {
        self.candidate_roots
            .iter()
            .filter_map(|root| project_config_candidate(root, |path| self.is_visible(path)))
            .collect()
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
