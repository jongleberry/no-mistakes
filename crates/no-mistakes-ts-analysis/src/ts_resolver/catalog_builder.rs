use rayon::prelude::*;

#[doc(hidden)]
pub struct CatalogBuilder<'a> {
    root: PathBuf,
    root_real: PathBuf,
    visible: crate::fx::PathSet,
    reference_visibility: Option<&'a crate::fx::PathSet>,
    visible_paths: &'a [PathBuf],
    visible_real: std::cell::OnceCell<BTreeSet<PathBuf>>,
    candidate_roots: Vec<PathBuf>,
    sources: Option<&'a dyn crate::source_access::SourceAccess>,
    // Parsed configs retain lexical paths because they define relative TypeScript semantics.
    states: BTreeMap<PathBuf, LoadedConfig>,
    by_folder: ByConfigFolder,
    direct_inputs: ConfigInputMap,
    // Canonical identities only guard recursive extends cycles across symlink spellings.
    loading: HashSet<PathBuf>,
    diagnostics: BTreeSet<TsConfigDiagnostic>,
    broken_dirs: BTreeSet<PathBuf>,
    held: Vec<HeldConfig>,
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
            reference_visibility: None,
            visible_real: std::cell::OnceCell::new(),
            candidate_roots,
            sources,
            states: BTreeMap::new(),
            direct_inputs: BTreeMap::new(),
            by_folder: ByConfigFolder::default(),
            loading: HashSet::new(),
            diagnostics: BTreeSet::new(),
            broken_dirs: BTreeSet::new(),
            held: Vec::new(),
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
    pub fn build(self) -> TsConfigCatalog {
        self.build_projected(|_| {})
    }

    fn build_projected(mut self, project: impl FnOnce(&mut Vec<CatalogConfig>)) -> TsConfigCatalog {
        let discovery_only = self.discovery_only_configs();
        // The legacy catalog loads a root's config only when its own path is
        // visible. One visible through a symlink is as new here as a scanned one.
        let (rooted, linked): (Vec<_>, Vec<_>) = self
            .rooted_candidates()
            .into_iter()
            .partition(|path| self.visible.contains(path));
        let unrooted = discovery_only.iter().cloned().chain(linked).collect::<Vec<_>>();
        let visible_roots = self
            .candidate_roots
            .iter()
            .filter_map(|root| project_config_candidate(root, |path| self.is_visible(path)));
        let seeded_configs = unrooted
            .iter()
            .chain(&rooted)
            .cloned()
            .chain(visible_roots)
            .collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        let mut referenced_configs = BTreeSet::new();
        let mut ref_links: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        let mut configs = Vec::new();
        // Rooted configs and everything they refer to load first, so a config
        // that both a root and the scan reach always counts as rooted.
        for (mut pending, rooted) in [(rooted, true), (unrooted, false)] {
            while let Some(path) = pending.pop() {
                let path = normalize_path(&path);
                // Initial root and visible-scan candidates own their lexical aliases.
                // Non-seeded references still collapse by real path to bound cycles.
                let key = match real_path(&path) {
                    Some(identity) if !seeded_configs.contains(&path) => identity,
                    _ => path.clone(),
                };
                if !seen.insert(key) {
                    continue;
                }
                let scan_only = discovery_only.contains(&path) && !referenced_configs.contains(&path);
                if let Some((mut effective, references)) = self.load_candidate(&path, rooted) {
                    if let Some(links) = ref_links.remove(&path) {
                        effective.linked_dirs.extend(links);
                    }
                    self.record_linked_references(&references, &mut ref_links);
                    referenced_configs.extend(references.iter().cloned());
                    pending.extend(references);
                    let mut config = CatalogConfig::automatic(path, effective, scan_only, rooted);
                    self.populate_linked_matcher(&mut config.matcher);
                    configs.push(config);
                }
            }
        }
        // A scan-discovered config can be referenced by another scan config
        // after it has loaded. Project-reference ownership is not ordering-dependent.
        for config in &mut configs {
            if referenced_configs.contains(&config.path) {
                config.ancestor_only = false;
            }
        }
        self.follow_broken_references(&configs);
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
        project(&mut configs);
        let has_emit_layouts = configs.iter().any(|config| config.emit_layout.is_some());
        let has_linked_configs = configs.iter().any(|c| !c.linked_dirs.is_empty() || c.matcher.linked.is_some());
        let indexes = ownership_indexes(&configs);
        TsConfigCatalog {
            configs,
            direct_inputs: self.direct_inputs,
            ownership_by_dir: indexes.ownership_by_dir,
            fallback_by_dir: indexes.fallback_by_dir,
            unrestricted_ownership: indexes.unrestricted_ownership,
            broken_dirs: self.broken_dirs.into_iter().collect(),
            held: self.held,
            empty: empty_config(&self.root),
            forced: false,
            covering_ownership: self.covering_ownership,
            has_emit_layouts,
            has_linked_configs,
            build_diagnostics: self.diagnostics,
            diagnostics: Mutex::new(BTreeSet::new()),
            runtime_diagnostics_gate: Mutex::new(()),
        }
    }
}
