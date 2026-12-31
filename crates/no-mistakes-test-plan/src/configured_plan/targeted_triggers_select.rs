use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::{Confidence, ImpactReason, SelectedTest};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) fn targeted_dependency_candidates(
    root: &Path,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
    (changed_targets, changed_tests): (
        &BTreeMap<PathBuf, BTreeSet<String>>,
        &BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    ),
) -> Vec<SelectedTest> {
    let requested_targets = changed_targets
        .values()
        .flat_map(|targets| targets.iter().cloned())
        .collect::<BTreeSet<_>>();
    let mut selected = Vec::new();
    for test_path in all_tests {
        let selected_targets = discovered
            .targets_by_path
            .get(test_path)
            .into_iter()
            .flatten()
            .filter(|target| {
                target
                    .project
                    .as_ref()
                    .is_some_and(|project| requested_targets.contains(project))
            })
            .cloned()
            .collect::<Vec<_>>();
        let target_names = selected_targets
            .iter()
            .filter_map(|target| target.project.as_ref())
            .collect::<BTreeSet<_>>();
        let mut matched_changes: BTreeSet<&PathBuf> = BTreeSet::new();
        for (changed, targets) in changed_targets {
            if targets.iter().any(|target| target_names.contains(&target)) {
                matched_changes.insert(changed);
            }
        }
        let mut matched_by_test = false;
        for (changed, tests) in changed_tests {
            if tests.contains(test_path) {
                matched_by_test = true;
                matched_changes.insert(changed);
            }
        }
        if matched_changes.is_empty() {
            continue;
        }
        let rel_test = relative_path(root, test_path);
        let reasons = matched_changes
            .into_iter()
            .map(|changed| {
                let changed_file = relative_path(root, changed);
                ImpactReason::new(
                    changed_file.clone(),
                    vec![changed_file, rel_test.clone()],
                    vec!["configured-trigger".to_string()],
                    vec![None],
                )
            })
            .collect();
        selected.push(SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: rel_test,
            confidence: Confidence::High,
            reasons,
            targets: if matched_by_test {
                Vec::new()
            } else {
                selected_targets
            },
        });
    }
    selected
}
