use super::{relative_path, DiscoveredTests, Path, PathBuf, SelectedTest, TestFramework};
use crate::integration_tests::project_config::resolve_config_path;
use crate::tests::{Confidence, ImpactReason};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Runner options such as globals and transforms apply even without a setup module.
/// Match both members of each listing/project pair without changing the runner command.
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
        .map(|path| {
            crate::codebase::ts_resolver::normalize_path(
                &no_mistakes_invocation::RepoPath::resolve_native_path(root, path),
            )
        })
        .collect();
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
            let mut selected = false;
            for raw in std::iter::once(command).chain(additional) {
                let path = resolved
                    .entry(raw)
                    .or_insert_with(|| resolve_config_path(root, raw));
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
