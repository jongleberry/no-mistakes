use dashmap::mapref::entry::Entry as ScopedEntry;
use dashmap::DashMap as ScopedDashMap;
use std::path::{Path as ScopedPath, PathBuf as ScopedPathBuf};
use std::sync::atomic::{AtomicUsize as ScopedAtomicUsize, Ordering as ScopedOrdering};
use std::sync::Arc as ScopedArc;
#[path = "scoped_facade.rs"]
mod facade;
#[path = "scoped_paths_alias.rs"]
mod paths_alias;
pub use facade::{
    compiler_local_target, ImportResolution, ImportResolverFacade, MappedPrefixEntry,
    WorkspaceFallbackResolver,
};

include!("scoped_classify.rs");

/// Identity of one selected catalog resolver scope within this facade.
///
/// The immutable catalog provides stable addresses for selected configurations.
/// Session cache keys retain exact visible identities; standalone scopes retain
/// full path keys. Both are constructed once per selected configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct ScopedResolverSelectionKey {
    config: usize,
    module_resolution: Option<(usize, usize)>,
    identity: (usize, usize),
}

impl ScopedResolverSelectionKey {
    fn new(config: &TsConfig, module_resolution: Option<&str>, identity: &[ScopedPathBuf]) -> Self {
        Self {
            config: std::ptr::from_ref::<TsConfig>(config) as usize,
            module_resolution: module_resolution
                .map(|value| (value.as_ptr() as usize, value.len())),
            identity: (identity.as_ptr() as usize, identity.len()),
        }
    }
}

#[derive(Default)]
struct ImporterSelectionCache {
    selections: ScopedDashMap<ScopedPathBuf, Option<usize>>,
    builds: ScopedAtomicUsize,
}

/// A resolver facade that chooses one cached `ImportResolver` scope for each
/// importer. It owns a normalized visibility view, so symlinked workspace
/// paths and real config identities share cached resolver outcomes.
pub struct ScopedImportResolver<'a> {
    catalog: &'a TsConfigCatalog,
    visible: Option<ResolverVisible<'a>>,
    fixed_resolver: Option<ImportResolver<'a>>,
    automatic_fixed_roots: Option<(ScopedPathBuf, ScopedPathBuf)>,
    caches: ScopedDashMap<ResolverCacheScopeKey, ScopedArc<ResolverResultCache>>,
    scope_caches: ScopedDashMap<ScopedResolverSelectionKey, ScopedArc<ResolverResultCache>>,
    has_module_suffixes: bool,
    has_custom_conditions: bool,
    has_possible_custom_conditions: bool,
    importer_selections: ScopedArc<ImporterSelectionCache>,
    scope_key_builds: ScopedAtomicUsize,
    scope_cache_lookups: ScopedAtomicUsize,
    session: Option<&'a dyn crate::ts_resolver::ResolverSession>,
    sources: Option<ScopedArc<dyn crate::source_access::SourceAccess>>,
    shared_cache: Option<&'a ImportResolutionCache>,
    queue_root: Option<&'a ScopedPath>,
}

impl<'a> ScopedImportResolver<'a> {
    pub fn with_shared_cache(self, cache: &'a ImportResolutionCache) -> Self {
        cache.attach_to(self)
    }

    /// None means no matching paths pattern; Some(None) means its target is unresolved.
    pub fn resolve_path_alias(
        &self,
        specifier: &str,
        importing_file: &ScopedPath,
    ) -> Option<Option<ScopedPathBuf>> {
        let resolve = |resolver: &ImportResolver<'_>| {
            if !resolver.matches_alias(specifier) {
                return None;
            }
            let Some(target) = resolver.resolve(specifier, importing_file) else {
                return Some(None);
            };
            // A matching paths pattern may fail and resolve through baseUrl.
            // Accept only mapped candidates, while sharing the ordinary cache.
            Some(
                resolver
                    .path_alias_candidates(specifier)
                    .contains(&target)
                    .then_some(target),
            )
        };
        if let Some(resolver) = self.fixed_resolver_for(importing_file) {
            return resolve(resolver);
        }
        resolve(&self.resolver_for(importing_file))
    }

    pub fn resolve(&self, specifier: &str, importing_file: &ScopedPath) -> Option<ScopedPathBuf> {
        if let Some(resolver) = self.fixed_resolver_for(importing_file) {
            return resolver.resolve(specifier, importing_file);
        }
        self.resolver_for(importing_file)
            .resolve(specifier, importing_file)
    }

    /// Resolve every candidate with the TypeScript configuration selected for
    /// this importer, including targets deleted before planning.
    pub fn resolution_candidates(
        &self,
        specifier: &str,
        importing_file: &ScopedPath,
    ) -> std::collections::BTreeSet<ScopedPathBuf> {
        if let Some(resolver) = self.fixed_resolver_for(importing_file) {
            return resolver.resolution_candidates(specifier, importing_file);
        }
        self.resolver_for(importing_file)
            .resolution_candidates(specifier, importing_file)
    }
    fn resolver_for(&self, importing_file: &ScopedPath) -> ImportResolver<'_> {
        let selection = self.importer_selection(importing_file);
        let (config, module_resolution, identity) = self.catalog.resolver_scope_at(selection);
        let observer = match self.session {
            Some(session) => session.resolver_observer(),
            None => crate::hooks::current_observer(),
        };
        // Construct directly with the selected cache. A temporary DashMap
        // allocates and initializes every shard on each importer lookup.
        let build = |cache| {
            let mut resolver =
                ImportResolver::from_config(ResolverTsConfig::Borrowed(config), observer, cache);
            resolver.module_suffixes =
                selection.and_then(|i| self.catalog.configs[i].module_suffixes.clone());
            resolver.bundler = module_resolution.is_some_and(|m| m.eq_ignore_ascii_case("bundler"));
            resolver.set_module_resolution(module_resolution);
            if let Some(visible) = self.visible.as_ref() {
                resolver.visible = Some(visible.clone());
            }
            if let Some(session) = self.session {
                resolver.interner = Some(session.path_interner_arc());
            }
            resolver.sources = self.sources.clone();
            if let Some(root) = self.queue_root {
                resolver.alias_order = (0..config.paths.len()).collect();
                resolver.policy = ImportResolutionPolicy::QueueCompatibility { root };
            }
            resolver.shared_cache = self.shared_cache;
            resolver
        };
        if self.shared_cache.is_some() && self.session.is_none() {
            return build(ImportResolver::standalone_cache());
        }
        let selection = ScopedResolverSelectionKey::new(config, module_resolution, identity);
        let cache = self
            .scope_caches
            .entry(selection)
            .or_insert_with(|| {
                self.scope_key_builds.fetch_add(1, ScopedOrdering::Relaxed);
                let key = ResolverCacheScopeKey::for_lookup(
                    config,
                    self.visible.as_ref().map(ResolverVisible::lookup),
                    module_resolution,
                    identity,
                )
                .with_queue_root(self.queue_root);
                // The exact, owned key reaches the registry only once per
                // selected scope. Repeated importers clone this Arc directly,
                // avoiding both a full visible-set clone and its hash.
                self.scope_cache_lookups
                    .fetch_add(1, ScopedOrdering::Relaxed);
                match self.session {
                    Some(session) => session.resolver_cache_for_scope(key),
                    None => match self.caches.entry(key) {
                        ScopedEntry::Occupied(entry) => ScopedArc::clone(entry.get()),
                        ScopedEntry::Vacant(entry) => {
                            let cache =
                                ScopedArc::new(DashMap::with_hasher(rustc_hash::FxBuildHasher));
                            entry.insert(ScopedArc::clone(&cache));
                            cache
                        }
                    },
                }
            })
            .clone();
        let mut resolver = build(cache);
        resolver.session_scoped = true;
        resolver.session_exact_visibility = self.session.is_some() && self.visible.is_some();
        resolver
    }
}

#[cfg(test)]
#[path = "scoped_tests.rs"]
mod scoped_tests;
