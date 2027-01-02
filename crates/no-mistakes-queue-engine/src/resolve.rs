use crate::extract::FileFacts;
use crate::factory_resolve::{definition_files, resolve_imported_queue_names};
use crate::graph_model::{InternalProducer, InternalWorker};
use crate::graph_resolution::{
    drop_unresolved_field_imports, queue_definitions, resolve_factory_defaults,
    resolve_job_option_sites, resolve_producers, resolve_workers,
};
use crate::{PathRemapper, TestScopeMatcher};
use no_mistakes_ts_analysis::path_remapper::FrozenPathRemapper;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

struct KnownFactsRemapper<'a> {
    inner: &'a dyn PathRemapper,
    facts: &'a HashMap<PathBuf, FileFacts>,
}

impl PathRemapper for KnownFactsRemapper<'_> {
    fn remap(&self, path: &Path) -> Option<PathBuf> {
        self.inner
            .remap(path)
            .filter(|mapped| self.facts.contains_key(mapped))
    }
}

pub fn resolve_queue_relationships_with_resolver<T, R: ImportResolverFacade>(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
    test_scope: &dyn TestScopeMatcher,
    builder: impl FnOnce(
        &Path,
        Vec<InternalProducer>,
        Vec<InternalWorker>,
        &HashMap<PathBuf, FileFacts>,
    ) -> T,
) -> T {
    let known_remapper = KnownFactsRemapper {
        inner: remapper,
        facts,
    };
    let mut working = facts.clone();
    let (producers, workers) = resolve(root, &mut working, resolver, &known_remapper, test_scope);
    builder(root, producers, workers, &working)
}

impl PathRemapper for FrozenPathRemapper {
    fn remap(&self, path: &Path) -> Option<PathBuf> {
        FrozenPathRemapper::remap(self, path)
    }
}

/// Resolve a fresh working map once. The frozen remapper can only return keys
/// from this map, unlike a caller-provided remapper on the borrowed entry point.
pub fn resolve_project<R: ImportResolverFacade>(
    root: &Path,
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    test_scope: &dyn TestScopeMatcher,
) -> (Vec<InternalProducer>, Vec<InternalWorker>) {
    let remapper = FrozenPathRemapper::from_paths(facts.keys().cloned());
    resolve(root, facts, resolver, &remapper, test_scope)
}

fn resolve<R: ImportResolverFacade>(
    root: &Path,
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
    test_scope: &dyn TestScopeMatcher,
) -> (Vec<InternalProducer>, Vec<InternalWorker>) {
    crate::publishers::resolve(facts, resolver, remapper);
    resolve_imported_queue_names(facts, resolver, remapper);
    let queue_defs = queue_definitions(facts);
    let definitions = definition_files(facts, root, test_scope);
    crate::graph_resolution::members::resolve(facts, resolver, remapper);
    drop_unresolved_field_imports(facts, &queue_defs, &definitions, resolver, remapper);
    let producers = resolve_producers(facts, &queue_defs, &definitions, resolver, remapper);
    resolve_job_option_sites(facts, &queue_defs, &definitions, resolver, remapper);
    resolve_factory_defaults(facts, resolver, remapper);
    crate::job_options::judge_into_facts(root, facts, test_scope);
    crate::worker_rate_limit::resolve(facts, resolver, remapper);
    crate::factory_broadcast::resolve(facts, resolver, remapper);
    crate::rate_limit::resolve(facts, resolver, remapper);
    crate::job_state::resolve_sites(facts, &queue_defs, &definitions, resolver, remapper);
    let workers = resolve_workers(root, facts, &definitions, resolver, remapper);
    crate::factory_coverage::resolve(root, facts, resolver, remapper, test_scope);
    (producers, workers)
}
