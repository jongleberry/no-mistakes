impl ImportResolver<'_> {
    pub fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn crate::ts_resolver::VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        self.classify_with_cache(
            specifier,
            importing_file,
            workspace,
            visible_files,
            kind,
            self.shared_cache,
        )
    }

    /// Reuse a caller-provided classification table for identical resolver inputs.
    pub fn classify_with_cache(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn crate::ts_resolver::VisiblePathLookup,
        kind: ImportKind,
        cache: Option<&ImportResolutionCache>,
    ) -> ImportClassification {
        if kind == ImportKind::RequireResolve && self.module_suffixes.is_some() {
            return self.clone().with_module_suffix_list(None)
                .classify_with_cache(specifier, importing_file, workspace, visible_files, kind, cache);
        }
        let emitted = if kind == ImportKind::Static
            && matches!(
                self.module_resolution,
                crate::workspace_resolution::TypeScriptResolutionMode::Node16
                    | crate::workspace_resolution::TypeScriptResolutionMode::NodeNext
            )
        {
            crate::ts_resolver::node_static_import_kind(workspace, importing_file)
        } else {
            kind
        };
        let load = crate::workspace_resolution::WorkspaceLoadKind::from(emitted);
        let classify = || {
            self.classify_uncached(
                specifier, importing_file, workspace, visible_files, load, kind,
            )
        };

        let Some(cache) = cache else {
            return classify();
        };
        // A static declaration import can share the package operation
        // with require while reading a different local file.
        let local = facade::local_load(importing_file, kind);
        let key = self.classification_key(specifier, importing_file, workspace, load, local == ImportKind::Type);
        self.increment("resolver.classification_requests", 1);
        cache
            .requests
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        cache
            .final_entries
            .entry(key)
            .or_insert_with(|| {
                self.increment("resolver.classifications", 1);
                cache
                    .classifications
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                classify()
            })
            .clone()
    }

    pub fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        self.increment("resolver.requests", 1);
        if !self.cache_enabled {
            self.increment("resolver.computations", 1);
            let resolved = self.resolve_uncached(specifier, importing_file);
            self.record_outcome(&resolved);
            return resolved;
        }

        let key = self.resolve_key(specifier, importing_file);

        // Prepared graph scopes share the session import table. Unprepared
        // legacy lookups can remap canonical aliases differently, so retain
        // their explicit raw projection rather than inferring equivalence.
        if let Some(cache) = self.shared_cache {
            if !self.session_exact_visibility || cache.shares_exact_scopes() {
                return self.resolve_cached(&cache.raw_entries, key, specifier);
            }
        }
        self.resolve_cached(&self.cache, key, specifier)
    }

    fn resolve_key(&self, specifier: &str, importing_file: &Path) -> ResolveKey {
        let importing_file = match &self.interner {
            Some(interner) => interner.intern_path(importing_file),
            None => Arc::<Path>::from(normalize_path(importing_file)),
        };
        let specifier = match &self.interner {
            Some(interner) => interner.intern_str(specifier),
            None => Arc::from(specifier),
        };
        ResolveKey {
            module_suffixes: self.module_suffixes.clone(),
            importing_file,
            specifier,
        }
    }

    fn classification_key(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        load: crate::workspace_resolution::WorkspaceLoadKind,
        local_types: bool,
    ) -> ClassificationKey {
        let ResolveKey {
            module_suffixes,
            importing_file,
            specifier,
        } = self.resolve_key(specifier, importing_file);
        let policy = match self.policy {
            ImportResolutionPolicy::Standard => ClassificationPolicy::Standard,
            ImportResolutionPolicy::QueueCompatibility { root } => ClassificationPolicy::Queue {
                root: match &self.interner {
                    Some(interner) => interner.intern_path(root),
                    None => Arc::from(normalize_path(root)),
                },
            },
        };
        ClassificationKey {
            module_suffixes,
            importing_file,
            specifier,
            policy,
            load,
            local_types,
            conditions: self.custom_conditions.clone(),
            workspace: workspace.projection_key(),
        }
    }

    fn resolve_cached(
        &self,
        cache: &ResolverResultCache,
        key: ResolveKey,
        specifier: &str,
    ) -> Option<PathBuf> {
        if let Some(cached) = cache.get(&key) {
            let resolved = cached.clone();
            drop(cached);
            self.increment("resolver.cache_hits", 1);
            return resolved;
        }
        match cache.entry(key) {
            Entry::Occupied(cached) => {
                let resolved = cached.get().clone();
                drop(cached);
                self.increment("resolver.cache_hits", 1);
                resolved
            }
            Entry::Vacant(entry) => {
                // Hold the shard entry while resolving so concurrent requests
                // cannot repeat successful or failed filesystem work.
                let resolved = self.resolve_uncached(specifier, &entry.key().importing_file);
                drop(entry.insert(resolved.clone()));
                self.increment("resolver.computations", 1);
                if self.session_scoped || self.shared_cache.is_some() {
                    self.increment("resolver.unique_keys", 1);
                }
                self.record_outcome(&resolved);
                resolved
            }
        }
    }

    fn record_outcome(&self, resolved: &Option<PathBuf>) {
        self.increment(
            if resolved.is_some() {
                "resolver.resolved"
            } else {
                "resolver.unresolved"
            },
            1,
        );
    }

    fn increment(&self, metric: &'static str, amount: u64) {
        if let Some(observer) = &self.observer {
            observer.increment(metric, amount);
        }
    }
}

include!("resolver_classify_one.rs");
