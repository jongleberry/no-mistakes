use super::types::TestRunner;
use super::ProjectTestFilter;
use crate::codebase::dependencies::graph::LinkedInputs;
use crate::codebase::ts_source::relative_slash_path;
use crate::integration_tests::runner_config::LinkedDiscoveryRoot;
use crate::integration_tests::types::ConfigProject;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) type LinkedTestMap = BTreeMap<(TestRunner, usize, PathBuf), (String, Vec<PathBuf>)>;

pub(super) fn linked_alias_for_root(
    root: &Path,
    runner: TestRunner,
    project: &ConfigProject,
    path: &Path,
    linked_roots: &[LinkedDiscoveryRoot],
) -> Option<(String, Vec<PathBuf>)> {
    if linked_roots.is_empty() || !matches!(runner, TestRunner::Playwright | TestRunner::Jest) {
        return None;
    }
    let config = project.command_config()?;
    for entry in linked_roots {
        if entry.runner != runner.as_str() || entry.config != config {
            continue;
        }
        if let Ok(rest) = path.strip_prefix(&entry.projected_dir) {
            let alias = entry.written_dir.join(rest);
            return Some((relative_slash_path(root, &alias), entry.followed.clone()));
        }
    }
    None
}

pub(super) fn match_vitest_via_links(
    root: &Path,
    runner: TestRunner,
    project: &ConfigProject,
    filters: &[ProjectTestFilter],
    path: &Path,
    links: &LinkedInputs,
    match_fn: impl Fn(TestRunner, &ConfigProject, &[ProjectTestFilter], &str) -> (bool, bool, bool),
) -> Option<(String, bool, Vec<PathBuf>)> {
    if runner != TestRunner::Vitest {
        return None;
    }
    for alias in links.directory_aliases(path) {
        let alias_rel = relative_slash_path(root, &alias);
        let (_, is_match, confirmed) = match_fn(runner, project, filters, &alias_rel);
        if is_match {
            let mut followed = Vec::new();
            links.project_walk(&alias, false, |link| followed.push(link.to_owned()));
            followed.sort();
            followed.dedup();
            return Some((alias_rel, confirmed, followed));
        }
    }
    None
}

pub(super) fn collect_all_linked_tests(
    root: &Path,
    all_projects: &BTreeMap<TestRunner, Result<Vec<ConfigProject>, String>>,
    discovery_files: &[PathBuf],
    linked_roots: &[LinkedDiscoveryRoot],
    links: Option<&LinkedInputs>,
) -> LinkedTestMap {
    let mut out = LinkedTestMap::new();
    let has_links = links.is_some_and(|l| !l.directory_links.is_empty());
    if !has_links && linked_roots.is_empty() {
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
            links,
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
    links: Option<&LinkedInputs>,
) -> LinkedTestMap {
    let mut out = LinkedTestMap::new();
    let has_links = links.is_some_and(|l| !l.directory_links.is_empty());
    if !has_links && linked_roots.is_empty() {
        return out;
    }
    for (index, project) in projects.iter().enumerate() {
        let Ok(filter) = super::runner_candidate_filter(runner, project) else {
            continue;
        };
        for path in discovery_files {
            let rel = relative_slash_path(root, path);
            if let Some((alias_rel, followed)) =
                linked_alias_for_root(root, runner, project, path, linked_roots)
            {
                if filter.is_match(&rel) {
                    let entry = out
                        .entry((runner, index, path.clone()))
                        .or_insert_with(|| (alias_rel, Vec::new()));
                    entry.1.extend(followed);
                }
            }
            if let Some(links) = links.filter(|l| !l.directory_links.is_empty()) {
                if runner == TestRunner::Vitest && !filter.is_match(&rel) {
                    if let Some((alias_rel, _, followed)) = match_vitest_via_links(
                        root,
                        runner,
                        project,
                        std::slice::from_ref(&filter),
                        path,
                        links,
                        |_, _, fs, candidate| {
                            let m = fs[0].is_match(candidate);
                            (m, m, m)
                        },
                    ) {
                        let entry = out
                            .entry((runner, index, path.clone()))
                            .or_insert_with(|| (alias_rel, Vec::new()));
                        entry.1.extend(followed);
                    }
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
