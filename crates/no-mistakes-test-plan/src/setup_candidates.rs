use crate::{configured_plan_candidates::bfs_path_find_set, plan};
use no_mistakes_core::tests::{Confidence, ImpactReason, SelectedTest};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::test_discovery::{playwright_fallback_target, DiscoveredTests};
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use std::collections::HashSet;
use std::path::Path;

/// A directory fallback can produce candidates beyond the normal catalog.
/// Include those paths in the implicit budget only. Explicit limits stand.
pub fn budget<'a>(
    root: &Path,
    discovered: &DiscoveredTests,
    candidates: impl Iterator<Item = &'a SelectedTest>,
    limit: usize,
    explicit: bool,
) -> usize {
    if explicit {
        return limit;
    }
    let extra = candidates
        .filter(|test| {
            let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, &test.test_file);
            !discovered.targets_by_path.contains_key(&path)
        })
        .map(|test| &test.test_file)
        .collect::<HashSet<_>>();
    limit.saturating_add(extra.len())
}

/// Follow known imports to resolved hooks, then add possible owners to the
/// plan only. No relationship from a hook to an uncertain test is proven.
pub fn candidates(
    root: &Path,
    graph: &DepGraph,
    file: &Path,
    discovered: Option<&DiscoveredTests>,
    filter: Option<&TestFileFilter>,
) -> Vec<SelectedTest> {
    let hooks = graph
        .possible_playwright_hooks()
        .flat_map(|project| project.setups.iter().map(|(path, _)| path.clone()))
        .collect::<HashSet<_>>();
    if hooks.is_empty() {
        return Vec::new();
    }
    let start = NodeId::file(file);
    let (_, parents) = bfs_path_find_set(graph, &start, &hooks);
    Trace::from_node(&start, &parents, &plan::relative_path(root, file))
        .candidates(root, graph, discovered, filter)
}

mod trace;
pub use trace::Trace;

impl Trace<'_> {
    pub fn candidates(
        &self,
        root: &Path,
        graph: &DepGraph,
        discovered: Option<&DiscoveredTests>,
        filter: Option<&TestFileFilter>,
    ) -> Vec<SelectedTest> {
        let inputs = self.inputs(root, graph);
        let mut selected = vec![];
        for project in graph.possible_playwright_hooks() {
            for (hook, _) in &project.setups {
                let Some((chain, via)) = inputs.get(hook) else {
                    continue;
                };
                for test in graph.unconfirmed_playwright_tests(project) {
                    if !project.any_folder_tests.contains(test)
                        && filter.is_some_and(|f| !f.is_match(root, test))
                    {
                        continue;
                    }
                    let test_file = plan::relative_path(root, test);
                    if discovered.is_some_and(|d| !d.allows_fallback(&test_file)) {
                        continue;
                    }
                    let mut targets = discovered
                        .and_then(|d| d.targets_by_path.get(test))
                        .into_iter()
                        .flatten()
                        .filter(|t| {
                            t.config == project.config && t.project == project.runner_project
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    if discovered.is_some() && targets.is_empty() {
                        // Discovery omits unreadable directories. Only emit this
                        // target when the saved matcher can still own the path.
                        if !project.any_folder_tests.contains(test) {
                            continue;
                        }
                        targets.push(playwright_fallback_target(
                            project.config.as_deref(),
                            project.runner_project.as_deref(),
                            &test_file,
                        ));
                    }
                    let mut path = chain.clone();
                    path.push(test_file.clone());
                    let mut via = via.clone();
                    via.push("playwright-setup".into());
                    let details = vec![None; via.len()];
                    selected.push(SelectedTest {
                        kind: None,
                        native_scope: Default::default(),
                        test_file,
                        confidence: Confidence::Low,
                        reasons: vec![ImpactReason::new(
                            self.changed.to_owned(),
                            path,
                            via,
                            details,
                        )],
                        targets,
                    });
                }
            }
        }
        selected
    }
}
