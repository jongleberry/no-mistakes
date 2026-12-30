use super::types::TestRunner;
use super::ProjectTestFilter;
use crate::codebase::ts_source::relative_slash_path;
use crate::integration_tests::runner_config::LinkedDiscoveryRoot;
use crate::integration_tests::types::ConfigProject;
use no_mistakes_ts_analysis::source_access::LinkedDirectoryAlias;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) type LinkedTestMap = BTreeMap<(TestRunner, usize, PathBuf), (String, Vec<PathBuf>)>;

pub(super) fn collect_all_linked_tests(
    root: &Path,
    all_projects: &BTreeMap<TestRunner, Result<Vec<ConfigProject>, String>>,
    discovery_files: &[PathBuf],
    linked_roots: &[LinkedDiscoveryRoot],
    linked_aliases: &[LinkedDirectoryAlias],
) -> LinkedTestMap {
    let mut out = LinkedTestMap::new();
    if linked_aliases.is_empty() && linked_roots.is_empty() {
        return out;
    }
    for runner in [TestRunner::Vitest, TestRunner::Jest, TestRunner::Playwright] {
        let Some(Ok(projects)) = all_projects.get(&runner) else {
            continue;
        };
        out.extend(collect_linked_discovery_tests(
            root,
            runner,
            projects,
            discovery_files,
            linked_roots,
            linked_aliases,
        ));
    }
    out
}

pub(super) fn collect_linked_discovery_tests(
    root: &Path,
    runner: TestRunner,
    projects: &[ConfigProject],
    discovery_files: &[PathBuf],
    linked_roots: &[LinkedDiscoveryRoot],
    linked_aliases: &[LinkedDirectoryAlias],
) -> LinkedTestMap {
    let mut out = LinkedTestMap::new();
    if runner == TestRunner::Vitest {
        if linked_aliases.is_empty() {
            return out;
        }
        let discovery_set =
            (linked_aliases.len() > 32).then(|| discovery_files.iter().collect::<BTreeSet<_>>());
        let candidates: Vec<_> = linked_aliases
            .iter()
            .filter(|entry| {
                !entry.followed.is_empty()
                    && discovery_set.as_ref().map_or_else(
                        || discovery_files.contains(&entry.target),
                        |set| set.contains(&entry.target),
                    )
            })
            .collect();
        if candidates.is_empty() {
            return out;
        }
        for (index, project) in projects.iter().enumerate() {
            let Ok(filter) = super::runner_candidate_filter(runner, project) else {
                continue;
            };
            for entry in &candidates {
                let rel = relative_slash_path(root, &entry.target);
                if filter.is_match(&rel) {
                    continue;
                }
                let alias_rel = relative_slash_path(root, &entry.alias);
                if filter.is_match(&alias_rel) {
                    let slot = out
                        .entry((runner, index, entry.target.clone()))
                        .or_insert_with(|| (alias_rel, Vec::new()));
                    slot.1.extend(entry.followed.iter().cloned());
                }
            }
        }
    } else if matches!(runner, TestRunner::Jest | TestRunner::Playwright) {
        let roots: Vec<_> = linked_roots
            .iter()
            .filter(|entry| entry.runner == runner.as_str())
            .collect();
        if roots.is_empty() {
            return out;
        }
        for (index, project) in projects.iter().enumerate() {
            let Some(config) = project.command_config() else {
                continue;
            };
            let matching_roots: Vec<_> = roots
                .iter()
                .copied()
                .filter(|entry| entry.config == config)
                .collect();
            if matching_roots.is_empty() {
                continue;
            }
            let Ok(filter) = super::runner_candidate_filter(runner, project) else {
                continue;
            };
            for path in discovery_files {
                let Some(entry) = matching_roots
                    .iter()
                    .copied()
                    .find(|entry| path.starts_with(&entry.projected_dir))
                else {
                    continue;
                };
                let Ok(rest) = path.strip_prefix(&entry.projected_dir) else {
                    continue;
                };
                let rel = relative_slash_path(root, path);
                if filter.is_match(&rel) {
                    let alias_rel = relative_slash_path(root, &entry.written_dir.join(rest));
                    let slot = out
                        .entry((runner, index, path.clone()))
                        .or_insert_with(|| (alias_rel, Vec::new()));
                    slot.1.extend(entry.followed.iter().cloned());
                }
            }
        }
    }
    for (_, followed) in out.values_mut() {
        followed.sort();
        followed.dedup();
    }
    out
}

pub(super) fn linked_test_filters(
    root: &Path,
    linked_tests: &LinkedTestMap,
) -> Vec<(TestRunner, ProjectTestFilter)> {
    let mut by_runner: BTreeMap<TestRunner, BTreeSet<String>> = BTreeMap::new();
    for (runner, _, path) in linked_tests.keys() {
        let rel = relative_slash_path(root, path);
        by_runner
            .entry(*runner)
            .or_default()
            .insert(super::literal_path_glob(&rel));
    }
    by_runner
        .into_iter()
        .filter_map(|(runner, globs)| {
            let include: Vec<String> = globs.into_iter().collect();
            ProjectTestFilter::from_patterns(&include, &[])
                .ok()
                .map(|filter| (runner, filter))
        })
        .collect()
}
