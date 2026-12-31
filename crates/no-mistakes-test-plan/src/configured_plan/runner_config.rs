mod transforms;
use super::{relative_path, DiscoveredTests, Path, PathBuf, SelectedTest, TestFramework};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::integration_tests::project_config::resolve_config_path;
use no_mistakes_core::tests::{Confidence, ImpactReason};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Runner options such as globals and transforms apply even without a setup module.
/// Match both members of each listing/project pair without changing the runner command.
pub fn candidates(
    framework: TestFramework,
    root: &Path,
    changed: &[PathBuf],
    discovered: &DiscoveredTests,
) -> Vec<SelectedTest> {
    with_graph(framework, root, changed, discovered, None)
}

pub(super) fn with_graph(
    framework: TestFramework,
    root: &Path,
    changed: &[PathBuf],
    discovered: &DiscoveredTests,
    analysis: Option<(
        &DepGraph,
        &no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
    )>,
) -> Vec<SelectedTest> {
    if !matches!(framework, TestFramework::Vitest | TestFramework::Jest) {
        return Vec::new();
    }
    let analysis = analysis.filter(|_| framework == TestFramework::Jest);
    let graph = analysis.map(|(graph, _)| graph);
    let changed: HashSet<_> = changed
        .iter()
        .map(|path| {
            no_mistakes_core::codebase::ts_resolver::normalize_path(
                &no_mistakes_invocation::RepoPath::resolve_native_path(root, path),
            )
        })
        .collect();
    let affected = analysis
        .map(|(graph, prepared)| transforms::affected_tests(prepared, graph, &changed, discovered))
        .unwrap_or_default();
    let mut imported = HashMap::new();
    let mut resolved = HashMap::new();
    let mut candidates = Vec::new();
    for test in &discovered.tests {
        let Some(targets) = discovered.targets_by_path.get(test) else {
            continue;
        };
        let mut configs = BTreeSet::new();
        let mut matching = Vec::new();
        for target in targets {
            let Some(command) = target.config.as_deref() else {
                continue;
            };
            let additional = discovered
                .additional_configs
                .get(test)
                .into_iter()
                .flatten()
                .filter(|input| input.command == command && input.project == target.project)
                .map(|input| input.path.as_str());
            let prior = (!affected.is_empty())
                .then(|| affected.get(&(test.clone(), command.to_owned(), target.project.clone())))
                .flatten();
            configs.extend(prior.into_iter().flatten().cloned());
            let mut selected = prior.is_some();
            for raw in std::iter::once(command).chain(additional) {
                let path = resolved
                    .entry(raw)
                    .or_insert_with(|| resolve_config_path(root, raw));
                if let Some(graph) = graph.filter(|_| raw != command) {
                    // One canonical graph walk per config, shared across its tests.
                    let inputs = imported.entry(raw).or_insert_with(|| {
                        graph
                            .runtime_import_sources_with_root_mocks(&[NodeId::file(&*path)], None)
                            .into_iter()
                            .filter(|p| changed.contains(p))
                            .map(|p| relative_path(root, &p))
                            .collect::<Vec<_>>()
                    });
                    configs.extend(inputs.iter().cloned());
                    selected |= !inputs.is_empty();
                }
                if changed.contains(path) {
                    configs.insert(relative_path(root, path));
                    selected = true;
                }
            }
            if selected {
                matching.push(target.clone());
            }
        }
        if matching.is_empty() {
            continue;
        }
        let test_file = relative_path(root, test);
        let reasons = configs
            .into_iter()
            .map(|config| {
                ImpactReason::new(
                    config.clone(),
                    vec![config, test_file.clone()],
                    vec!["runner-config".to_string()],
                    Vec::new(),
                )
            })
            .collect();
        candidates.push(SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file,
            confidence: Confidence::High,
            reasons,
            targets: matching,
        });
    }
    candidates
}
