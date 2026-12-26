use super::super::{Confidence, SelectedTest};
use super::project_candidates::AffectedProjects;
use super::DiscoveredTests;
use crate::codebase::dependencies::graph::DepGraph;
use std::collections::BTreeSet;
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
    let mut affected = AffectedProjects::default();
    for (config, state) in projects {
        if let Some(&file) = changed.get(&state.file) {
            affected
                .files
                .entry((config.as_deref(), state.project.as_deref()))
                .or_default()
                .insert(file);
        }
    }
    affected.candidates(
        root,
        discovered,
        "playwright-storage-state",
        Confidence::High,
    )
}
