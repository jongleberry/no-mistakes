impl<'a> ImportResolver<'a> {
    pub fn new(tsconfig: &'a TsConfig) -> Self {
        Self::new_observed(tsconfig, crate::hooks::current_observer())
    }

    #[doc(hidden)]
    pub fn new_observed(
        tsconfig: &'a TsConfig,
        observer: Option<std::sync::Arc<dyn crate::hooks::MetricsObserver>>,
    ) -> Self {
        #[cfg(test)]
        scoped_cache_tests::STANDALONE_BUILDS.with(|count| count.set(count.get() + 1));
        let config = ResolverTsConfig::Borrowed(tsconfig);
        Self::from_config(config, observer, Arc::default())
    }

    /// Own the configuration for request-scoped facades that select it per importer.
    pub fn new_owned(tsconfig: std::sync::Arc<TsConfig>) -> ImportResolver<'static> {
        ImportResolver::from_config(
            ResolverTsConfig::Owned(tsconfig),
            crate::hooks::current_observer(),
            Arc::default(),
        )
    }

    /// Build an owned resolver whose visibility and result cache belong to one
    /// request-scoped analysis session.
    pub fn new_owned_in_session(
        tsconfig: std::sync::Arc<TsConfig>,
        visible: std::sync::Arc<dyn VisiblePathLookup>,
        session: &dyn crate::ts_resolver::ResolverSession,
    ) -> ImportResolver<'static> {
        let mut resolver = Self::new_owned(tsconfig);
        resolver.cache =
            session.resolver_cache_for_visible(resolver.tsconfig(), Some(visible.as_ref()));
        resolver.session_exact_visibility = visible.scope_identity().is_some();
        resolver.visible = Some(ResolverVisible::Owned(visible));
        resolver.session_scoped = true;
        resolver.observer = session.resolver_observer();
        resolver.interner = Some(session.path_interner_arc());
        resolver.sources = session.resolver_sources();
        resolver
    }

    fn from_config(
        tsconfig: ResolverTsConfig<'a>,
        observer: Option<std::sync::Arc<dyn crate::hooks::MetricsObserver>>,
        cache: Arc<ResolverResultCache>,
    ) -> Self {
        let config = tsconfig.get();
        let mut alias_order: Vec<usize> = (0..config.paths.len()).collect();
        alias_order.sort_by(|&a, &b| {
            let left_star = config.paths[a].0.find('*');
            let right_star = config.paths[b].0.find('*');
            left_star
                .is_some()
                .cmp(&right_star.is_some())
                .then_with(|| {
                    right_star
                        .unwrap_or(config.paths[b].0.len())
                        .cmp(&left_star.unwrap_or(config.paths[a].0.len()))
                })
                .then(a.cmp(&b))
        });

        Self {
            tsconfig,
            visible: None,
            alias_order,
            bundler: false,
            module_resolution: crate::workspace_resolution::TypeScriptResolutionMode::Bundler,
            module_suffixes: None,
            custom_conditions: None,
            policy: ImportResolutionPolicy::Standard,
            cache_enabled: true,
            cache,
            shared_cache: None,
            session_scoped: false,
            session_exact_visibility: false,
            observer,
            interner: None,
            sources: None,
        }
    }

    // Preserve the standalone queue analyzer's historical resolution policy.
    pub fn with_queue_compatibility(mut self, root: &'a Path) -> Self {
        self.detach_scope_cache();
        self.alias_order = (0..self.tsconfig().paths.len()).collect();
        self.policy = ImportResolutionPolicy::QueueCompatibility { root };
        self
    }

    pub fn new_in_session(
        tsconfig: &'a TsConfig,
        visible: Option<&'a dyn VisiblePathLookup>,
        session: &dyn crate::ts_resolver::ResolverSession,
    ) -> Self {
        let cache = session.resolver_cache_for_visible(tsconfig, visible);
        // This constructor receives an explicit TsConfig without a catalog.
        // Match new() and new_in_session_with_prepared() for package lookup
        // without enabling bundler-specific URL suffix handling.
        let mut resolver = Self::new_in_session_with_cache(tsconfig, visible, cache, session, None);
        resolver.module_resolution = crate::workspace_resolution::TypeScriptResolutionMode::Bundler;
        resolver
    }

    /// Build a session resolver over an already-normalized owned visible view.
    #[doc(hidden)]
    pub fn new_in_session_with_prepared(
        tsconfig: &'a TsConfig,
        visible: std::sync::Arc<dyn VisiblePathLookup>,
        session: &dyn crate::ts_resolver::ResolverSession,
    ) -> Self {
        let mut resolver = Self::new_observed(tsconfig, session.resolver_observer());
        resolver.cache = session.resolver_cache_for_visible(tsconfig, Some(visible.as_ref()));
        resolver.session_exact_visibility = visible.scope_identity().is_some();
        resolver.visible = Some(ResolverVisible::Owned(visible));
        resolver.session_scoped = true;
        resolver.interner = Some(session.path_interner_arc());
        resolver.sources = session.resolver_sources();
        resolver
    }

    /// Build a session resolver with a caller-prepared cache for this exact
    /// configuration and visibility universe. Batch callers use this after
    /// resolving their distinct configurations once, avoiding repeated
    /// construction of the repository-sized session cache key per importer.
    pub fn new_in_session_with_cache(
        tsconfig: &'a TsConfig,
        visible: Option<&'a dyn VisiblePathLookup>,
        cache: std::sync::Arc<ResolverResultCache>,
        session: &dyn crate::ts_resolver::ResolverSession,
        mode: Option<&str>,
    ) -> Self {
        let mut resolver = Self::new_observed(tsconfig, session.resolver_observer());
        resolver.bundler = mode.is_some_and(|m| m.eq_ignore_ascii_case("bundler"));
        resolver.set_module_resolution(mode);
        resolver.cache = cache;
        resolver.session_exact_visibility =
            visible.is_some_and(|paths| paths.scope_identity().is_some());
        resolver.visible = visible.map(ResolverVisible::Borrowed);
        resolver.session_scoped = true;
        resolver.interner = Some(session.path_interner_arc());
        resolver.sources = session.resolver_sources();
        resolver
    }

    /// Returns `true` if `specifier` matches any configured tsconfig path
    /// alias pattern, regardless of whether the target exists on disk. An alias
    /// without a file is no error on its own: `resolve-check` reports it only when
    /// nothing else, such as a package or a builtin, provides the name.
    pub fn matches_alias(&self, specifier: &str) -> bool {
        let specifier = strip_specifier_query_fragment(specifier);
        self.tsconfig()
            .paths
            .iter()
            .any(|(pattern, _)| match_alias(pattern, specifier).is_some())
    }

    /// Returns `true` if `specifier` matches tsconfig `paths` only via the
    /// catch-all `"*"` entry (no exact or narrower wildcard alias matches it).
    pub fn matches_only_catchall_alias(&self, specifier: &str) -> bool {
        let specifier = strip_specifier_query_fragment(specifier);
        let mut matched_catchall = false;
        for (pattern, _) in &self.tsconfig().paths {
            if match_alias(pattern, specifier).is_some() {
                if pattern == "*" {
                    matched_catchall = true;
                } else {
                    return false;
                }
            }
        }
        matched_catchall
    }

    fn tsconfig(&self) -> &TsConfig {
        self.tsconfig.get()
    }

    fn matching_aliases<'resolver>(
        &'resolver self,
        specifier: &'resolver str,
    ) -> impl Iterator<Item = (String, &'resolver [String])> + 'resolver {
        let match_limit = match self.policy {
            ImportResolutionPolicy::Standard => 1,
            ImportResolutionPolicy::QueueCompatibility { .. } => usize::MAX,
        };
        self.alias_order
            .iter()
            .filter_map(move |idx| {
                let (pattern, replacements) = &self.tsconfig().paths[*idx];
                match_alias(pattern, specifier).map(|capture| (capture, replacements.as_slice()))
            })
            .take(match_limit)
    }
}

include!("resolver_mode.rs");
