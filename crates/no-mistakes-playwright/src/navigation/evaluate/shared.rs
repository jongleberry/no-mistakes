//! Thread-safe per-run module cache and standalone module summaries.

use super::shared_exports::StarExportIndex;
use super::shared_summary::{check_statically_inert, compute_summary, CycleGuard, StaticCheck};
use super::types::StaticModuleExports;
use super::{FileNavigation, NavigationModules};
use no_mistakes_ts_facts::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

#[derive(Clone, Copy, Debug)]
pub(super) struct ModuleSummary {
    /// True when evaluating this module standalone reaches no spec, records no
    /// navigations or unparsed files, sets no global `test.use` options, and
    /// writes no cells belonging to another module.
    pub(super) is_inert: bool,
    pub(super) reaches_spec: bool,
}

pub(super) struct SharedModules<'a> {
    inner: &'a (dyn NavigationModules + Sync),
    pub(super) spec_set: FxHashSet<PathBuf>,
    facts_cache: RwLock<FxHashMap<PathBuf, Option<Arc<FileNavigation>>>>,
    unparsed_cache: RwLock<FxHashMap<PathBuf, bool>>,
    static_exports_cache: RwLock<FxHashMap<PathBuf, Option<Arc<StaticModuleExports>>>>,
    resolve_cache: RwLock<FxHashMap<(PathBuf, String), Option<PathBuf>>>,
    summaries: RwLock<FxHashMap<PathBuf, ModuleSummary>>,
    star_exports: RwLock<FxHashMap<PathBuf, Option<Arc<StarExportIndex>>>>,
}

impl<'a> SharedModules<'a> {
    pub(super) fn new(
        inner: &'a (dyn NavigationModules + Sync),
        spec_set: FxHashSet<PathBuf>,
    ) -> Self {
        Self {
            inner,
            spec_set,
            facts_cache: RwLock::new(fx_map()),
            unparsed_cache: RwLock::new(fx_map()),
            static_exports_cache: RwLock::new(fx_map()),
            resolve_cache: RwLock::new(fx_map()),
            summaries: RwLock::new(fx_map()),
            star_exports: RwLock::new(fx_map()),
        }
    }

    pub(super) fn static_exports(&self, path: &Path) -> Option<Arc<StaticModuleExports>> {
        if let Some(cached) = self
            .static_exports_cache
            .read()
            .expect("static_exports lock")
            .get(path)
        {
            return cached.clone();
        }
        let loaded = self.inner.static_exports(path).map(Arc::new);
        self.static_exports_cache
            .write()
            .expect("static_exports lock")
            .entry(path.to_path_buf())
            .or_insert_with(|| loaded.clone())
            .clone()
    }

    pub(super) fn summary(&self, path: &Path) -> ModuleSummary {
        if self.spec_set.contains(path) {
            return ModuleSummary {
                is_inert: false,
                reaches_spec: true,
            };
        }
        if let Some(&cached) = self.summaries.read().expect("summary lock").get(path) {
            return cached;
        }
        let Some(_guard) = CycleGuard::enter_summary(path) else {
            return ModuleSummary {
                is_inert: false,
                reaches_spec: false,
            };
        };
        let summary = if self
            .static_exports(path)
            .is_some_and(|exports| exports.is_inert)
        {
            ModuleSummary {
                is_inert: true,
                reaches_spec: false,
            }
        } else {
            let mut visited = fx_set();
            match check_statically_inert(self, path, &mut visited) {
                StaticCheck::Inert => ModuleSummary {
                    is_inert: true,
                    reaches_spec: false,
                },
                StaticCheck::ReachesSpec => ModuleSummary {
                    is_inert: false,
                    reaches_spec: true,
                },
                StaticCheck::NotInert => compute_summary(self, path),
            }
        };
        self.summaries
            .write()
            .expect("summary lock")
            .entry(path.to_path_buf())
            .or_insert(summary);
        summary
    }

    pub(super) fn star_export_index(
        &self,
        path: &Path,
        facts: &FileNavigation,
    ) -> Option<Arc<StarExportIndex>> {
        if facts.star_exports.is_empty() {
            return None;
        }
        if let Some(cached) = self
            .star_exports
            .read()
            .expect("star_exports lock")
            .get(path)
        {
            return cached.clone();
        }
        let Some(_guard) = CycleGuard::enter_star_export(path) else {
            return None;
        };
        let index = StarExportIndex::build(self, path, facts);
        let mut guard = self.star_exports.write().expect("star_exports lock");
        guard
            .entry(path.to_path_buf())
            .or_insert_with(|| index.map(Arc::new))
            .clone()
    }
}

impl NavigationModules for SharedModules<'_> {
    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        let key = (importer.to_path_buf(), specifier.to_owned());
        if let Some(cached) = self.resolve_cache.read().expect("resolve lock").get(&key) {
            return cached.clone();
        }
        let resolved = self.inner.resolve(specifier, importer);
        self.resolve_cache
            .write()
            .expect("resolve lock")
            .entry(key)
            .or_insert_with(|| resolved.clone())
            .clone()
    }

    fn facts(&self, path: &Path) -> Option<Arc<FileNavigation>> {
        if let Some(cached) = self.facts_cache.read().expect("facts lock").get(path) {
            return cached.clone();
        }
        let loaded = self.inner.facts(path);
        self.facts_cache
            .write()
            .expect("facts lock")
            .entry(path.to_path_buf())
            .or_insert_with(|| loaded.clone())
            .clone()
    }

    fn is_unparsed(&self, path: &Path) -> bool {
        if let Some(&cached) = self.unparsed_cache.read().expect("unparsed lock").get(path) {
            return cached;
        }
        let unparsed = self.inner.is_unparsed(path);
        *self
            .unparsed_cache
            .write()
            .expect("unparsed lock")
            .entry(path.to_path_buf())
            .or_insert(unparsed)
    }
}
