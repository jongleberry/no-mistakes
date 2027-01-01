use super::{Arc, DashMap, DepGraph, PathBuf, ScopedImportResolver};
use no_mistakes_core::codebase::dependencies::graph::TestRuntimeEdges;
use no_mistakes_core::codebase::rules::runtime_aliases;

pub(super) struct Projection {
    pub(super) edges: Option<Arc<TestRuntimeEdges>>,
    pub(super) cache: DashMap<PathBuf, Arc<Vec<PathBuf>>>,
}

#[derive(Default)]
pub(super) struct Projections {
    pub(super) gaps: dashmap::DashSet<PathBuf>,
    by_selection: DashMap<Option<usize>, Arc<Projection>>,
}

impl Projections {
    pub(super) fn select(
        &self,
        graph: &DepGraph,
        projects: &[super::config::ConfigSetupData],
        index: Option<usize>,
        resolver: &ScopedImportResolver<'_>,
    ) -> Arc<Projection> {
        self.by_selection
            .entry(index)
            .or_insert_with(|| {
                let aliases = index.and_then(|i| projects[i].aliases.as_ref());
                Arc::new(Projection {
                    edges: runtime_aliases::project(
                        graph,
                        aliases.map_or(&[][..], std::slice::from_ref),
                        Some(resolver),
                    ),
                    cache: DashMap::new(),
                })
            })
            .clone()
    }
}
