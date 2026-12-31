use super::{relative_path, DiscoveredTests};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, VitestSetupProject};
use no_mistakes_core::codebase::test_discovery::playwright_fallback_target;
use no_mistakes_core::tests::{Confidence, ImpactReason, SelectedTest};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn candidates<'a>(
    root: &Path,
    graph: &DepGraph,
    discovered: &DiscoveredTests,
    changed: impl Iterator<Item = &'a PathBuf>,
) -> Vec<SelectedTest> {
    let mut projects = graph.storage_state_projects().peekable();
    if projects.peek().is_none() {
        return Vec::new();
    }
    let changed = changed.collect::<BTreeSet<_>>();
    let mut owners = BTreeMap::new();
    let mut selected = Vec::new();
    let mut proven = BTreeMap::new();
    let mut possible = BTreeMap::new();
    let has_dependencies = graph.playwright_setup_projects().next().is_some();
    for (project, state) in projects {
        if changed.contains(&state.file) {
            // Configured planning suppresses storage edges. A reader may also
            // be a prerequisite elsewhere, even outside the output scope.
            if has_dependencies {
                for test in &project.tests {
                    let starts =
                        if state.certain && project.matches_setup(&relative_path(root, test)) {
                            &mut proven
                        } else {
                            &mut possible
                        };
                    starts
                        .entry(&state.file)
                        .or_insert_with(BTreeSet::new)
                        .insert(test);
                }
            }
            if !project.any_folder_tests.is_empty() {
                selected.extend(directory_candidates(
                    root,
                    graph,
                    discovered,
                    project,
                    &state.file,
                    "playwright-storage-state",
                ));
            }
            owners
                .entry((&project.config, &state.project))
                .or_insert_with(Vec::new)
                .push((relative_path(root, &state.file), project, state.certain));
        }
    }
    if owners.is_empty() {
        return Vec::new();
    }
    for (path, targets) in &discovered.targets_by_path {
        let test_file = relative_path(root, path);
        let mut confidence = Confidence::Low;
        let mut files = BTreeSet::<&String>::new();
        let targets = targets
            .iter()
            .filter(|target| {
                if let Some(reads) = owners.get(&(&target.config, &target.project)) {
                    for (file, project, certain) in reads {
                        files.insert(file);
                        if *certain && project.matches_setup(&test_file) {
                            confidence = Confidence::High;
                        }
                    }
                    true
                } else {
                    false
                }
            })
            .cloned()
            .collect::<Vec<_>>();
        if targets.is_empty() {
            continue;
        }
        let reasons = files
            .into_iter()
            .map(|file| {
                ImpactReason::new(
                    file.clone(),
                    vec![file.clone(), test_file.clone()],
                    vec!["playwright-storage-state".into()],
                    vec![None],
                )
            })
            .collect();
        selected.push(SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file,
            confidence,
            reasons,
            targets,
        });
    }
    for (starts, confidence) in [(proven, Confidence::High), (possible, Confidence::Low)] {
        if !starts.is_empty() {
            selected.extend(
                no_mistakes_core::tests::configured_plan::project_traversal::continuation(
                    root,
                    graph,
                    discovered,
                    starts,
                    "playwright-storage-state",
                    confidence,
                ),
            );
        }
    }
    selected
}

// Discovery cannot emit a target for an unreadable testDir. Use the same
// possible project ownership as hook selection, including nested exclusions.
pub(super) fn directory_candidates(
    root: &Path,
    graph: &DepGraph,
    discovered: &DiscoveredTests,
    project: &VitestSetupProject,
    file: &Path,
    via: &str,
) -> Vec<SelectedTest> {
    let changed_file = relative_path(root, file);
    graph
        .unconfirmed_playwright_tests(project)
        .filter(|test| project.any_folder_tests.contains(*test))
        .map(|test| relative_path(root, test))
        .filter(|file| discovered.allows_fallback(file))
        .map(|test_file| {
            let target = playwright_fallback_target(
                project.config.as_deref(),
                project.runner_project.as_deref(),
                &test_file,
            );
            let reason = ImpactReason::new(
                changed_file.clone(),
                vec![changed_file.clone(), test_file.clone()],
                vec![via.into()],
                vec![None],
            );
            SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file,
                confidence: Confidence::Low,
                reasons: vec![reason],
                targets: vec![target],
            }
        })
        .collect()
}
