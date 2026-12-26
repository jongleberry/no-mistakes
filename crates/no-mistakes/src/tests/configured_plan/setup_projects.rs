use super::super::{Confidence, SelectedTest};
use super::project_candidates::AffectedProjects;
use super::DiscoveredTests;
use crate::codebase::dependencies::graph::DepGraph;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

// A setup project can have downstream projects of its own. Follow only
// dependency names from the same config, even when package names repeat.
pub(super) fn candidates(
    root: &Path,
    graph: &DepGraph,
    discovered: &DiscoveredTests,
    changed: &[PathBuf],
) -> Vec<SelectedTest> {
    let mut downstream = BTreeMap::new();
    for (project, setup) in graph.playwright_setup_projects() {
        for dependency in &setup.dependencies {
            downstream
                .entry((project.config.as_deref(), dependency.as_deref()))
                .or_insert_with(Vec::new)
                .push(setup.name.as_deref());
        }
    }
    if downstream.is_empty() {
        return Vec::new();
    }
    let mut storage = BTreeMap::new();
    for (config, state) in graph.storage_state_projects() {
        if let Some(project) = state.project.as_deref() {
            storage.entry(&state.file).or_insert_with(Vec::new).push((
                config.as_deref(),
                project,
                false,
            ));
        }
    }
    let mut affected = AffectedProjects::default();
    let mut possible = AffectedProjects::default();
    for file in changed {
        let mut pending = discovered
            .targets_by_path
            .get(file)
            .into_iter()
            .flatten()
            .filter_map(|target| {
                Some((target.config.as_deref(), target.project.as_deref()?, false))
            })
            .collect::<Vec<_>>();
        pending.extend(storage.get(file).into_iter().flatten().copied());
        let origins = pending
            .iter()
            .map(|&(config, name, _)| (config, name))
            .collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        while let Some((config, name, uncertain)) = pending.pop() {
            if !seen.insert((config, name, uncertain)) {
                continue;
            }
            // An opaque array or spread could include this prerequisite.
            for key in [Some(name), None] {
                let inferred = uncertain || key.is_none();
                for &project in downstream.get(&(config, key)).into_iter().flatten() {
                    // A valid Playwright dependency cannot close a cycle.
                    if project
                        .is_some_and(|target| target == name || origins.contains(&(config, target)))
                    {
                        continue;
                    }
                    let owners = if inferred {
                        &mut possible
                    } else {
                        &mut affected
                    };
                    owners
                        .files
                        .entry((config, project))
                        .or_default()
                        .insert(file);
                    if let Some(project) = project {
                        pending.push((config, project, inferred));
                    }
                }
            }
        }
    }
    let mut candidates = affected.candidates(
        root,
        discovered,
        "playwright-project-dependency",
        Confidence::High,
    );
    candidates.extend(possible.candidates(
        root,
        discovered,
        "possible-playwright-project-dependency",
        Confidence::Low,
    ));
    candidates
}
