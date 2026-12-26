use super::super::{Confidence, ImpactReason, SelectedTest};
use super::{relative_path, DiscoveredTests};
use crate::codebase::dependencies::graph::DepGraph;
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
    for (config, state) in projects {
        if changed.contains(&state.file) {
            owners
                .entry((config, &state.project))
                .or_insert_with(BTreeSet::new)
                .insert(relative_path(root, &state.file));
        }
    }
    if owners.is_empty() {
        return Vec::new();
    }
    let mut selected = Vec::new();
    for (path, targets) in &discovered.targets_by_path {
        let mut files = BTreeSet::<&String>::new();
        let targets = targets
            .iter()
            .filter(|target| {
                if let Some(file) = owners.get(&(&target.config, &target.project)) {
                    files.extend(file);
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
        let test_file = relative_path(root, path);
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
            confidence: Confidence::High,
            reasons,
            targets,
        });
    }
    selected
}
