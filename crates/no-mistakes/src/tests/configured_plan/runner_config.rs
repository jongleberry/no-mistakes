use super::{relative_path, DiscoveredTests, Path, PathBuf, SelectedTest, TestFramework};
use crate::tests::{Confidence, ImpactReason};
use std::collections::{BTreeSet, HashSet};

/// Runner options such as globals and transforms apply even without a setup module.
/// Use the config actually passed to the runner so overlapping projects stay separate.
pub(super) fn candidates(
    framework: TestFramework,
    root: &Path,
    changed: &[PathBuf],
    discovered: &DiscoveredTests,
) -> Vec<SelectedTest> {
    if !matches!(framework, TestFramework::Vitest | TestFramework::Jest) {
        return Vec::new();
    }
    let changed: HashSet<_> = changed
        .iter()
        .map(|file| relative_path(root, file))
        .collect();
    let mut candidates = Vec::new();
    for test in &discovered.tests {
        let Some(targets) = discovered.targets_by_path.get(test) else {
            continue;
        };
        let matching: Vec<_> = targets
            .iter()
            .filter(|target| {
                target
                    .config
                    .as_ref()
                    .is_some_and(|path| changed.contains(path))
            })
            .cloned()
            .collect();
        if matching.is_empty() {
            continue;
        }
        let test_file = relative_path(root, test);
        let configs: BTreeSet<_> = matching
            .iter()
            .filter_map(|target| target.config.as_ref())
            .collect();
        let reasons = configs
            .into_iter()
            .map(|config| {
                ImpactReason::new(
                    config.clone(),
                    vec![config.clone(), test_file.clone()],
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
