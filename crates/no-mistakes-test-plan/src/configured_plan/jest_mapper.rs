//! A runtime Jest alias has no proven graph edge. Follow reverse dependencies from
//! imports matching a known key (else unresolved loads); keep only affected mappers' tests.
use super::{relative_path, DiscoveredTests, SelectedTest, TestFramework};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::test_discovery::{runner_candidate_filter, TestRunner};
use no_mistakes_core::codebase::workspaces::IndexedWorkspaceMap;
use no_mistakes_core::tests::configured_plan_candidates::bfs_path_find_set_from;
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::{Confidence, ImpactReason};
use no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases;
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::HashSet;
use std::path::PathBuf;

pub(super) fn candidates(
    framework: TestFramework,
    prepared: &PreparedTestPlanRequest,
    graph: &DepGraph,
    discovered: &DiscoveredTests,
    tests: &HashSet<PathBuf>,
    changed: &[PathBuf],
) -> Vec<SelectedTest> {
    if framework != TestFramework::Jest {
        return Vec::new();
    }
    let projects = prepared.setup_projects(framework).unwrap_or_default();
    let root = &prepared.root;
    let mut candidates = Vec::new();
    for project in projects
        .iter()
        .filter(|p| matches!(p.runtime_aliases, RuntimeAliases::Unknown))
    {
        let modules = changed
            .iter()
            .filter(|path| {
                path.file_name().is_some_and(|name| name != "package.json")
                    && path.extension().is_some_and(|ext| ext != "md")
                    && no_mistakes_core::tests::configured_plan::vitest_setup_fallback::scope::extensions::is_module(project, path)
            })
            .collect::<Vec<_>>();
        if modules.is_empty() {
            continue;
        }
        let Ok(filter) = runner_candidate_filter(TestRunner::Jest, project) else {
            continue;
        };
        let starts = affected_files(
            project,
            graph,
            tests,
            prepared.prepared_graph_config().workspace(),
        );
        for node in starts {
            let Some(file) = node.as_file() else { continue };
            let Some(targets) = discovered.targets_by_path.get(file) else {
                continue;
            };
            let test_file = relative_path(root, file);
            if !filter.is_match(&test_file) {
                continue;
            }
            let matching = targets
                .iter()
                .filter(|t| {
                    t.config.as_deref() == project.command_config()
                        && t.project == project.runner_project_arg
                })
                .cloned()
                .collect::<Vec<_>>();
            if matching.is_empty() {
                continue;
            }
            let reasons = modules
                .iter()
                .map(|path| {
                    let changed = relative_path(root, path);
                    ImpactReason::new(
                        changed.clone(),
                        vec![changed, test_file.clone()],
                        vec!["possible-jest-mapper".into()],
                        vec![None],
                    )
                })
                .collect();
            candidates.push(SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file,
                confidence: Confidence::Low,
                reasons,
                targets: matching,
            });
        }
    }
    candidates
}

fn affected_files(
    project: &no_mistakes_core::integration_tests::types::ConfigProject,
    graph: &DepGraph,
    tests: &HashSet<PathBuf>,
    workspace: &IndexedWorkspaceMap,
) -> Vec<NodeId> {
    let mut starts = mapper_sources(project, graph, workspace);
    if starts.is_empty() {
        return starts;
    }
    starts.sort();
    let (hits, _) = bfs_path_find_set_from(graph, &starts, tests);
    starts.extend(hits.into_iter().map(|(node, _)| node));
    starts
}

fn mapper_sources(
    project: &no_mistakes_core::integration_tests::types::ConfigProject,
    graph: &DepGraph,
    workspace: &IndexedWorkspaceMap,
) -> Vec<NodeId> {
    let patterns = project
        .jest
        .as_ref()
        .and_then(|j| j.unread_mapper_patterns.as_ref())
        .filter(|keys| !keys.is_empty())
        .and_then(|keys| {
            keys.iter()
                .map(|key| regress::Regex::new(key))
                .collect::<Result<Vec<_>, _>>()
                .ok()
        });
    graph
        .import_resolutions(true)
        .filter_map(|(file, mut imports)| {
            imports
                .any(|(specifier, target, kind)| {
                    if kind == ImportKind::Type {
                        return false;
                    }
                    // A known key can redirect even a resolved relative import. Without
                    // keys, preserve resolved aliases such as ts-jest paths.
                    if let Some(patterns) = &patterns {
                        return patterns
                            .iter()
                            .any(|pattern| pattern.find(specifier).is_some());
                    }
                    target.is_none()
                        && !specifier.starts_with("node:")
                        && (specifier.contains(':')
                            || workspace.specifier_is_undeclared(specifier, file, kind.into()))
                })
                .then(|| NodeId::file(file))
        })
        .collect()
}
