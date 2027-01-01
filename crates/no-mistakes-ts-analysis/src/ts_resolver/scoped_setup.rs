impl<'a> ScopedImportResolver<'a> {
    /// Resolve against the real filesystem. This is needed before consumers
    /// remap symlinked route-import paths into their visible graph universe.
    pub fn unbounded(catalog: &'a TsConfigCatalog) -> Self {
        Self::build(catalog, None, None)
    }

    /// Resolve against a caller-provided frozen visibility view without an
    /// analysis session. Runner-config discovery uses this before the graph
    /// session exists, while still selecting configuration per importer.
    pub fn from_visible(catalog: &'a TsConfigCatalog, visible: &dyn VisiblePathLookup) -> Self {
        // One resolver keeps one visible set, so an identity separates its
        // caches as well as a sorted copy of every path would.
        let visible = PreparedVisible::from_shared(visible.normalized_visible());
        Self::build(
            catalog,
            Some(ResolverVisible::Owned(std::sync::Arc::new(visible))),
            None,
        )
    }

    /// Preserve a request's projected lookup before a graph session exists.
    pub fn from_prepared_lookup(
        catalog: &'a TsConfigCatalog,
        visible: std::sync::Arc<dyn VisiblePathLookup>,
    ) -> Self {
        Self::build(catalog, Some(ResolverVisible::Owned(visible)), None)
    }

    /// Reuse the invocation-owned cache registry for each selected config.
    pub fn new_in_session(
        catalog: &'a TsConfigCatalog,
        visible: &dyn VisiblePathLookup,
        session: &'a dyn crate::ts_resolver::ResolverSession,
    ) -> Self {
        Self::build(
            catalog,
            Some(ResolverVisible::Owned(session.normalized_visible(visible))),
            Some(session),
        )
    }

    /// Build a session-scoped resolver over an already-normalized visible view
    /// without walking or re-normalizing it again.
    #[doc(hidden)]
    pub fn new_in_session_with_prepared(
        catalog: &'a TsConfigCatalog,
        visible: std::sync::Arc<dyn VisiblePathLookup>,
        session: &'a dyn crate::ts_resolver::ResolverSession,
    ) -> Self {
        Self::build(
            catalog,
            Some(ResolverVisible::Owned(visible)),
            Some(session),
        )
    }

    pub fn from_lookup(
        catalog: &'a TsConfigCatalog,
        visible: &dyn VisiblePathLookup,
        session: Option<&'a dyn crate::ts_resolver::ResolverSession>,
    ) -> Self {
        Self::build(
            catalog,
            Some(ResolverVisible::Owned(match session {
                Some(session) => session.normalized_visible(visible),
                None => visible.normalized_visible(),
            })),
            session,
        )
    }

    pub fn with_sources(
        mut self,
        sources: std::sync::Arc<dyn crate::source_access::SourceAccess>,
    ) -> Self {
        if let Some(resolver) = self.fixed_resolver.as_mut() {
            resolver.sources = Some(ScopedArc::clone(&sources));
        }
        self.sources = Some(sources);
        self
    }

    fn build(
        catalog: &'a TsConfigCatalog,
        visible: Option<ResolverVisible<'a>>,
        session: Option<&'a dyn crate::ts_resolver::ResolverSession>,
    ) -> Self {
        let sources = session.and_then(ResolverSession::resolver_sources);
        let fixed_resolver =
            Self::fixed_resolver(catalog, visible.as_ref(), session, sources.as_ref());
        let automatic_fixed_roots = match (catalog.is_forced(), fixed_resolver.as_ref()) {
            (false, Some(resolver)) => Some((
                canonical_or_normalized(catalog.root_dir()),
                canonical_or_normalized(&resolver.tsconfig().dir),
            )),
            _ => None,
        };
        Self {
            catalog,
            visible,
            fixed_resolver,
            automatic_fixed_roots,
            caches: ScopedDashMap::new(),
            scope_caches: ScopedDashMap::new(),
            has_module_suffixes: catalog.configs.iter().any(|c| c.module_suffixes.is_some()),
            has_custom_conditions: catalog
                .configs
                .iter()
                .any(|c| !c.custom_conditions.is_empty()),
            has_possible_custom_conditions: catalog
                .configs
                .iter()
                .any(|c| !c.possible_custom_conditions.is_empty()),
            importer_selections: ScopedArc::new(ImporterSelectionCache {
                selections: ScopedDashMap::new(),
                builds: ScopedAtomicUsize::new(0),
            }),
            scope_key_builds: ScopedAtomicUsize::new(0),
            scope_cache_lookups: ScopedAtomicUsize::new(0),
            session,
            sources,
            shared_cache: None,
            queue_root: None,
        }
    }

    fn fixed_resolver(
        catalog: &'a TsConfigCatalog,
        visible: Option<&ResolverVisible<'a>>,
        session: Option<&'a dyn crate::ts_resolver::ResolverSession>,
        sources: Option<&ScopedArc<dyn crate::source_access::SourceAccess>>,
    ) -> Option<ImportResolver<'a>> {
        let config = catalog.fixed_config()?;
        let observer = match session {
            Some(session) => session.resolver_observer(),
            None => crate::hooks::current_observer(),
        };
        let mut resolver = ImportResolver::new_observed(config, observer);
        resolver.module_suffixes = catalog.configs[0].module_suffixes.clone();
        let mode = catalog.configs[0].resolution_mode();
        resolver.bundler = mode.is_some_and(|m| m.eq_ignore_ascii_case("bundler"));
        resolver.set_module_resolution(mode);
        resolver.visible = visible.cloned();
        if let Some(session) = session {
            let lookup = visible.map(ResolverVisible::lookup);
            resolver.cache = if resolver.bundler {
                session.resolver_cache_for_scope(ResolverCacheScopeKey::for_lookup(
                    config, lookup, mode, &[],
                ))
            } else {
                session.resolver_cache_for_visible(config, lookup)
            };
            resolver.interner = Some(session.path_interner_arc());
        }
        resolver.sources = sources.cloned();
        resolver.session_scoped = session.is_some();
        resolver.session_exact_visibility = session.is_some() && visible.is_some();
        Some(resolver)
    }
}

fn canonical_or_normalized(path: &Path) -> PathBuf {
    match path.canonicalize() {
        Ok(path) => normalize_path(&path),
        Err(_) => normalize_path(path),
    }
}

impl CatalogConfig {
    fn resolution_mode(&self) -> Option<&str> {
        self.configured.then(|| no_mistakes_ts_facts::module_resolution::effective_mode(
            self.module.as_deref(),
            self.module_resolution.as_deref(),
        ))
    }
}
