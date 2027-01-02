impl TsConfigCatalog {
    /// Build an automatic catalog from the caller's already-discovered paths.
    ///
    /// Workspace package-root discovery delegates to `crate::hooks::load_workspace_from_files`
    /// when no prepared workspace is supplied; register hooks via `crate::hooks::register_hooks`
    /// or use `Self::from_visible_and_sources_with_workspace` for standalone callers.
    #[doc(hidden)]
    pub fn from_visible(
        root: &Path,
        candidate_roots: &[PathBuf],
        visible_paths: &[PathBuf],
    ) -> Self {
        CatalogBuilder::new(root, candidate_roots, visible_paths, None, None).build()
    }

    /// Same as [`Self::from_visible`], reusing the invocation source cache
    /// (requires registered analysis hooks for workspace package-root discovery).
    #[doc(hidden)]
    pub fn from_visible_and_sources(
        root: &Path,
        candidate_roots: &[PathBuf],
        visible_paths: &[PathBuf],
        sources: &dyn crate::source_access::SourceAccess,
    ) -> Self {
        CatalogBuilder::new(root, candidate_roots, visible_paths, Some(sources), None).build()
    }

    /// Build an automatic catalog from invocation-owned sources and already
    /// prepared workspace facts. This avoids reparsing workspace manifests
    /// solely to discover package-local tsconfig roots.
    #[doc(hidden)]
    pub fn from_visible_and_sources_with_workspace(
        root: &Path,
        candidate_roots: &[PathBuf],
        visible_paths: &[PathBuf],
        sources: &dyn crate::source_access::SourceAccess,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
    ) -> Self {
        CatalogBuilder::new(
            root,
            candidate_roots,
            visible_paths,
            Some(sources),
            Some(workspace),
        )
        .build()
    }

    /// Make the legacy explicit `--tsconfig` behavior available through the
    /// scoped interface. The supplied config deliberately owns every importer.
    #[doc(hidden)]
    pub fn forced(root: &Path, config: TsConfig, path: Option<PathBuf>) -> Self {
        let root = normalize_path(root);
        let (effective, build_diagnostics) = match path.as_deref() {
            Some(path) => forced_effective_config(&root, path),
            None => (None, BTreeSet::new()),
        };
        let path = match path.as_deref().and_then(real_path) {
            Some(path) => path,
            None => normalize_path(&config.dir.join("tsconfig.json")),
        };
        let configs = vec![CatalogConfig::forced(path, config, effective)];
        let has_emit_layouts = configs.iter().any(|config| config.emit_layout.is_some());
        let indexes = ownership_indexes(&configs);
        Self {
            empty: empty_config(&root),
            configs,
            ownership_by_dir: indexes.ownership_by_dir,
            fallback_by_dir: indexes.fallback_by_dir,
            unrestricted_ownership: indexes.unrestricted_ownership,
            broken_dirs: Vec::new(),
            held: Vec::new(),
            forced: true,
            covering_ownership: false,
            has_emit_layouts,
            has_linked_configs: false,
            build_diagnostics,
            diagnostics: Mutex::new(BTreeSet::new()),
            direct_inputs: BTreeMap::new(),
            runtime_diagnostics_gate: Mutex::new(()),
        }
    }

    pub fn has_path_aliases(&self) -> bool {
        self.configs.iter().any(|entry| !entry.config.paths.is_empty())
    }

    #[doc(hidden)]
    pub fn map_config_scopes<T>(
        &self,
        mut f: impl FnMut(&TsConfig, &Path, &Path) -> T,
    ) -> Vec<T> {
        self.configs
            .iter()
            .map(|entry| f(&entry.config, &entry.matcher.dir, &entry.matcher.real_dir))
            .collect()
    }

    #[doc(hidden)]
    pub fn silent_resolver_scope_index_for(&self, importing_file: &Path) -> Option<usize> {
        self.silent_selection(importing_file)
    }

    pub fn config_for(&self, importing_file: &Path) -> &TsConfig {
        self.selection(importing_file)
            .map(|index| &self.configs[index].config)
            .unwrap_or(&self.empty)
    }

    /// Return the one resolver configuration only when it is safe to bypass
    /// per-importer ownership selection. Automatic catalogs remain automatic:
    /// provenance still reports `forced: false`.
    pub fn fixed_config(&self) -> Option<&TsConfig> {
        let config = self.configs.first()?;
        if self.forced {
            return Some(&config.config);
        }
        if self.covering_ownership {
            return None;
        }
        if self.configs.len() != 1 || !self.broken_dirs.is_empty() {
            return None;
        }
        let has_diagnostics = !self.build_diagnostics.is_empty()
            || !self
                .diagnostics
                .lock()
                .expect("tsconfig catalog diagnostics mutex poisoned")
                .is_empty();
        if has_diagnostics {
            return None;
        }
        let root_config = root_project_config(&self.empty.dir);
        let root_dir = match real_path(&self.empty.dir) {
            Some(path) => path,
            None => self.empty.dir.clone(),
        };
        (root_config.as_ref() == Some(&config.path) && root_dir == config.matcher.dir)
            .then_some(&config.config)
    }

    pub fn provenance_for(&self, importing_file: &Path) -> TsConfigProvenance {
        let importer = normalize_path(importing_file);
        let config = self
            .selection(&importer)
            .map(|index| self.configs[index].path.clone());
        TsConfigProvenance {
            importer,
            config,
            forced: self.forced,
        }
    }

    /// Select a catalog entry once for a persistent consumer. The index is
    /// request-local and is only meaningful with this catalog instance.
    pub fn resolver_scope_index_for(&self, importing_file: &Path) -> Option<usize> {
        self.selection(importing_file)
    }

    fn scoped_selection(&self, file: &Path, session: &dyn ResolverSession) -> Option<usize> {
        self.select(file, |p| session.importer_alias(p).map(|alias| alias.to_path_buf()), &|file, candidates| {
            self.push_diagnostic(self.ambiguity(file, candidates));
        })
    }

    pub fn resolver_scope_at(
        &self,
        index: Option<usize>,
    ) -> (&TsConfig, Option<&str>, &[PathBuf]) {
        index.map_or((&self.empty, None, &[]), |index| {
            let config = &self.configs[index];
            (
                &config.config,
                config.resolution_mode(),
                &config.identity,
            )
        })
    }

    /// Use the same mode and conditions when Playwright shares classifications with the graph.
    pub fn owned_resolver_at(&self, index: Option<usize>) -> ImportResolver<'static> {
        let (config, mode, _) = self.resolver_scope_at(index);
        let mut resolver = ImportResolver::new_owned(std::sync::Arc::new(config.clone()));
        resolver.bundler = mode == Some("bundler");
        resolver.set_module_resolution(mode);
        if let Some(index) = index {
            resolver = resolver.with_custom_conditions(&self.configs[index].custom_conditions);
        }
        resolver
    }

    pub fn is_forced(&self) -> bool {
        self.forced
    }

    pub fn root_dir(&self) -> &Path {
        &self.empty.dir
    }
}
