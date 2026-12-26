use super::super::{Confidence, ImpactReason, SelectedTest};
use super::{relative_path, DiscoveredTests};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type ProjectKey<'a> = (Option<&'a str>, Option<&'a str>);

#[derive(Default)]
pub(super) struct AffectedProjects<'a> {
    pub(super) files: BTreeMap<ProjectKey<'a>, BTreeSet<&'a PathBuf>>,
}

impl AffectedProjects<'_> {
    pub(super) fn candidates(
        self,
        root: &Path,
        discovered: &DiscoveredTests,
        via: &str,
        confidence: Confidence,
    ) -> Vec<SelectedTest> {
        let affected = self.files;
        if affected.is_empty() {
            return Vec::new();
        }
        let mut selected = Vec::new();
        for (path, targets) in &discovered.targets_by_path {
            let mut files = BTreeSet::new();
            let targets = targets
                .iter()
                .filter(|target| {
                    let key = (target.config.as_deref(), target.project.as_deref());
                    let Some(changes) = affected.get(&key) else {
                        return false;
                    };
                    files.extend(changes.iter().copied());
                    true
                })
                .cloned()
                .collect::<Vec<_>>();
            if targets.is_empty() {
                continue;
            }
            let test_file = relative_path(root, path);
            let reasons = files
                .into_iter()
                .map(|file| {
                    let changed_file = relative_path(root, file);
                    ImpactReason {
                        path: vec![changed_file.clone(), test_file.clone()],
                        changed_file,
                        via: vec![via.into()],
                        via_details: vec![None],
                    }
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
}
