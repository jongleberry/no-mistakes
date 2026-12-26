use crate::extract::FileFacts;
use crate::factory_resolve::{definition_files, resolve_imported_queue_names};
use crate::graph_model::{InternalProducer, InternalWorker};
use crate::graph_resolution::{
    drop_unresolved_field_imports, queue_definitions, resolve_factory_defaults,
    resolve_job_option_sites, resolve_producers, resolve_workers,
};
use crate::{PathRemapper, TestScopeMatcher};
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
    let mut facts = facts.clone();
    resolve_imported_queue_names(&mut facts, resolver, &known_remapper);
    let queue_defs = queue_definitions(&facts);
    let definitions = definition_files(&facts, root, test_scope);
    drop_unresolved_field_imports(
        &mut facts,
        &queue_defs,
        &definitions,
        resolver,
        &known_remapper,
    );
    let producers = resolve_producers(
        &mut facts,
        &queue_defs,
        &definitions,
        resolver,
        &known_remapper,
    );
    resolve_job_option_sites(
        &mut facts,
        &queue_defs,
        &definitions,
        resolver,
        &known_remapper,
    );
    resolve_factory_defaults(&mut facts, resolver, &known_remapper);
    crate::job_options::judge_into_facts(root, &mut facts, test_scope);
    crate::worker_rate_limit::resolve(&mut facts, resolver, &known_remapper);
    crate::rate_limit::resolve(&mut facts, resolver, &known_remapper);
    crate::job_state::resolve_sites(
        &mut facts,
        &queue_defs,
        &definitions,
        resolver,
        &known_remapper,
    );
    let workers = resolve_workers(root, &facts, &definitions, resolver, &known_remapper);
    builder(root, producers, workers, &facts)
}
