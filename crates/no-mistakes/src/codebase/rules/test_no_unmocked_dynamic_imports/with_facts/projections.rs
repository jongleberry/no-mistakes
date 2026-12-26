use super::{Arc, CheckFactMap, DashMap, DepGraph, Path, PathBuf, Result, ScopedImportResolver};
use crate::codebase::dependencies::graph::TestRuntimeEdges;
use crate::codebase::rules::runtime_aliases::{self, Aliases};
use crate::codebase::test_discovery::{compile_project_filter, ProjectTestFilter};
use crate::codebase::ts_source::relative_slash_path;
use crate::integration_tests::types::Framework;

pub(super) struct Projection {
    pub(super) edges: Option<Arc<TestRuntimeEdges>>,
    pub(super) cache: DashMap<PathBuf, Arc<Vec<PathBuf>>>,
}

#[derive(Default)]
pub(super) struct Projections {
    pub(super) gaps: dashmap::DashSet<PathBuf>,
    projects: Vec<(ProjectTestFilter, Aliases)>,
    by_selection: DashMap<Vec<usize>, Arc<Projection>>,
}

impl Projections {
    pub(super) fn new(root: &Path, shared: &CheckFactMap) -> Result<Self> {
        let mut result = Self::default();
        for facts in shared.integration_runner_configs.values() {
            for framework in [Framework::Jest, Framework::Vitest] {
                let Some(Ok(projects)) = facts.projects_for(framework) else {
                    continue;
                };
                for project in projects {
                    let filter = compile_project_filter(&project)?;
                    result.projects.push((filter, Aliases::new(root, &project)));
                }
            }
        }
        Ok(result)
    }

    pub(super) fn select(
        &self,
        graph: &DepGraph,
        root: &Path,
        file: &Path,
        resolver: &ScopedImportResolver<'_>,
    ) -> Arc<Projection> {
        let relative = relative_slash_path(root, file);
        let selected = self
            .projects
            .iter()
            .enumerate()
            .filter_map(|(i, (filter, _))| filter.is_match(&relative).then_some(i))
            .collect::<Vec<_>>();
        self.by_selection
            .entry(selected.clone())
            .or_insert_with(|| {
                let policies = selected
                    .iter()
                    .map(|&i| self.projects[i].1.clone())
                    .collect::<Vec<_>>();
                Arc::new(Projection {
                    edges: runtime_aliases::project(graph, &policies, Some(resolver)),
                    cache: DashMap::new(),
                })
            })
            .clone()
    }
}
