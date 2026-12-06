use crate::queue::extract::FileFacts;
use crate::queue::graph_model::{InternalProducer, InternalWorker};
use crate::queue::test_scope::ConfiguredTestScope;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(in crate::queue) struct QueuePathRemapper(
    pub(in crate::queue) crate::codebase::ts_source::FrozenPathRemapper,
);

impl no_mistakes_rules_queues::PathRemapper for QueuePathRemapper {
    fn remap(&self, path: &Path) -> Option<PathBuf> {
        self.0.remap(path)
    }
}

pub(in crate::queue) fn resolve_queue_relationships_with_resolver<
    T,
    R: crate::codebase::ts_resolver::ImportResolverFacade,
>(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    test_scope: &ConfiguredTestScope,
    builder: impl FnOnce(
        &Path,
        Vec<InternalProducer>,
        Vec<InternalWorker>,
        &HashMap<PathBuf, FileFacts>,
    ) -> T,
) -> T {
    let remapper = QueuePathRemapper(crate::codebase::ts_source::FrozenPathRemapper::from_paths(
        facts.keys().cloned(),
    ));
    no_mistakes_rules_queues::resolve_queue_relationships_with_resolver(
        root, facts, resolver, &remapper, test_scope, builder,
    )
}

pub(super) fn resolve_legacy_queue_relationships<T>(
    root: &Path,
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    filter: Option<&globset::GlobSet>,
    shared: &crate::codebase::check_facts::CheckFactMap,
    builder: impl FnOnce(
        &Path,
        Vec<InternalProducer>,
        Vec<InternalWorker>,
        &HashMap<PathBuf, FileFacts>,
        &ConfiguredTestScope,
    ) -> T,
) -> T {
    let facts = super::queue_project_facts_from_shared(shared, filter, root);
    let visible_files: crate::fx::PathSet = shared.files().iter().cloned().collect();
    let base_resolver = super::queue_import_resolver(tsconfig, root, &visible_files);
    let workspace =
        crate::codebase::package_analysis::load_indexed_from_files(root, shared.files())
            .unwrap_or_default();
    let resolver = crate::codebase::ts_resolver::WorkspaceFallbackResolver::new(
        &base_resolver,
        &workspace,
        &visible_files,
    );
    let test_scope = ConfiguredTestScope::empty();
    resolve_queue_relationships_with_resolver(
        root,
        &facts,
        &resolver,
        &test_scope,
        |root, producers, workers, facts| builder(root, producers, workers, facts, &test_scope),
    )
}
