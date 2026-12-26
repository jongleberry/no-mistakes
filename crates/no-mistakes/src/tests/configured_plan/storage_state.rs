use super::super::{Confidence, ImpactReason, SelectedTest};
use super::{relative_path, DiscoveredTests};
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::ConfigProject;
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn candidates<'a>(
    root: &Path,
    projects: &[ConfigProject],
    discovered: &DiscoveredTests,
    changed: impl Iterator<Item = &'a PathBuf>,
) -> Vec<SelectedTest> {
    if !projects
        .iter()
        .any(|p| p.playwright_storage_state.is_some())
    {
        return Vec::new();
    }
    let changed = changed.collect::<BTreeSet<_>>();
    let mut owners = BTreeMap::new();
    for project in projects {
        let Some(path) = &project.playwright_storage_state else {
            continue;
        };
        // Playwright opens storageState from cwd even for nested configs.
        let path = normalize_path(&RepoPath::resolve_os_path(root, path));
        if changed.contains(&path) {
            owners.insert(
                (&project.config, &project.runner_project_arg),
                relative_path(root, &path),
            );
        }
    }
    if owners.is_empty() {
        return Vec::new();
    }
    let mut selected = Vec::new();
    for (path, targets) in &discovered.targets_by_path {
        let mut files = BTreeSet::new();
        let targets = targets
            .iter()
            .filter(|target| {
                if let Some(file) = owners.get(&(&target.config, &target.project)) {
                    files.insert(file);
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
