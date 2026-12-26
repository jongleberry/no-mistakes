use super::super::{Confidence, ImpactReason, SelectedTest};
use super::{relative_path, DiscoveredTests};
use crate::codebase::dependencies::graph::{DepGraph, VitestSetupProject};
use crate::codebase::test_discovery::playwright_fallback_target;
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
    for (project, state) in projects {
        if changed.contains(&state.file) {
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
            .map(|file| ImpactReason {
                changed_file: file.clone(),
                path: vec![file.clone(), test_file.clone()],
                via: vec!["playwright-storage-state".into()],
                via_details: vec![None],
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
            let reason = ImpactReason {
                changed_file: changed_file.clone(),
                path: vec![changed_file.clone(), test_file.clone()],
                via: vec![via.into()],
                via_details: vec![None],
            };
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
