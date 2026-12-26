use super::{
    normalize_path, AnalysisDataset, AnalysisResources, AnalysisSession, Arc, Entry, Path,
    PathInterner, ResolverCacheScopeKey, ResolverResultCache, SourceStore, TsConfig,
};
use crate::codebase::ts_resolver::VisiblePathLookup;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_ts_analysis::source_access::{JsonParseOutcome, SourceAccess, SourceReadOutcome};

impl AnalysisSession {
    #[doc(hidden)]
    pub fn workspace(&self, root: &Path) -> Arc<IndexedWorkspaceMap> {
        self.dataset(root).workspace()
    }

    /// Return the invocation-owned result cache for one exact resolver scope.
    pub(crate) fn resolver_cache(
        &self,
        tsconfig: &TsConfig,
        visible: Option<&[std::path::PathBuf]>,
    ) -> Arc<ResolverResultCache> {
        let visible = visible.map(|paths| paths.iter().cloned().collect::<crate::fx::PathSet>());
        self.resolver_cache_for_visible(
            tsconfig,
            visible.as_ref().map(|v| v as &dyn VisiblePathLookup),
        )
    }

    pub(crate) fn resolver_cache_for_scope(
        &self,
        scope: ResolverCacheScopeKey,
    ) -> Arc<ResolverResultCache> {
        match self.resolver_caches.entry(scope) {
            Entry::Occupied(entry) => Arc::clone(entry.get()),
            Entry::Vacant(entry) => {
                self.increment("resolver.scope_constructions", 1);
                let cache = Arc::new(ResolverResultCache::default());
                entry.insert(Arc::clone(&cache));
                cache
            }
        }
    }

    pub(crate) fn resolver_cache_for_visible(
        &self,
        tsconfig: &TsConfig,
        visible: Option<&dyn VisiblePathLookup>,
    ) -> Arc<ResolverResultCache> {
        self.increment("resolver.scope_cache_requests", 1);
        let prepared = visible
            .filter(|visible| visible.scope_identity().is_none())
            .map(|visible| self.prepared_visible(visible));
        self.resolver_cache_for_scope(ResolverCacheScopeKey::for_lookup(
            tsconfig,
            prepared
                .as_deref()
                .map(|v| v as &dyn VisiblePathLookup)
                .or(visible),
            None,
            &[],
        ))
    }
}

impl no_mistakes_ts_analysis::ts_resolver::ResolverSession for AnalysisSession {
    fn resolver_cache_for_visible(
        &self,
        tsconfig: &TsConfig,
        visible: Option<&dyn VisiblePathLookup>,
    ) -> Arc<ResolverResultCache> {
        AnalysisSession::resolver_cache_for_visible(self, tsconfig, visible)
    }

    fn resolver_cache_for_scope(&self, scope: ResolverCacheScopeKey) -> Arc<ResolverResultCache> {
        AnalysisSession::resolver_cache_for_scope(self, scope)
    }

    fn normalized_visible(&self, visible: &dyn VisiblePathLookup) -> Arc<dyn VisiblePathLookup> {
        AnalysisSession::normalized_visible(self, visible)
    }

    fn resolver_observer(
        &self,
    ) -> Option<Arc<dyn no_mistakes_ts_analysis::hooks::MetricsObserver>> {
        self.observer()
            .cloned()
            .map(crate::ts_analysis_hooks::metrics_observer)
    }

    fn path_interner_arc(&self) -> Arc<PathInterner> {
        AnalysisSession::interner_arc(self)
    }

    fn resolver_sources(&self) -> Option<Arc<dyn SourceAccess>> {
        Some(Arc::clone(&self.resources) as Arc<dyn SourceAccess>)
    }
}

impl AnalysisResources {
    fn source_store_for_path(&self, path: &Path) -> Arc<SourceStore> {
        let path = normalize_path(path);
        let matching = self
            .datasets
            .iter()
            .filter(|entry| path.starts_with(entry.key()))
            .max_by_key(|entry| entry.key().components().count())
            .map(|entry| (entry.key().clone(), Arc::clone(entry.value())));
        match matching {
            Some((root, cell)) => cell
                .get_or_init(|| {
                    Arc::new(AnalysisDataset::new_observed(&root, self.observer.clone()))
                })
                .sources_for(&root),
            None => Arc::clone(&self.supplemental_sources),
        }
    }
}

impl SourceAccess for AnalysisResources {
    fn read_path(&self, path: &Path) -> SourceReadOutcome {
        self.source_store_for_path(path).read_path(path)
    }

    fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
        self.source_store_for_path(path).read_source_path(path)
    }

    fn parse_json_path(&self, path: &Path) -> JsonParseOutcome {
        self.source_store_for_path(path).parse_json_path(path)
    }
}
