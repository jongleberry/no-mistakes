use super::{relative_path, slash_path, tests_with_target_configs};
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::config::v2::schema::NoMistakesConfig;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn is_configured_solution(root: &Path, config: &NoMistakesConfig, rel: &str) -> bool {
    no_mistakes::codebase::dotnet::is_solution_path(rel)
        && config.tests.dotnet.solutions.iter().any(|solution| {
            slash_path(&relative_path(
                root,
                &crate::config::resolve(root, Path::new(&slash_path(solution))),
            )) == rel
        })
}

pub(super) fn is_test_path(rel: &str) -> bool {
    slash_path(rel).split('/').any(|part| {
        part == "Tests" || part == "tests" || part.ends_with(".Tests") || part.ends_with(".Test")
    })
}

pub(super) fn explicit_test_projects(root: &Path, config: &NoMistakesConfig) -> BTreeSet<PathBuf> {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(root);
    config
        .tests
        .dotnet
        .projects
        .values()
        .filter(|project| project.test)
        .map(|project| {
            no_mistakes::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                &root,
                Path::new(&project.project),
            ))
        })
        .collect()
}

pub(super) fn project_is_test(
    facts: &no_mistakes::codebase::dotnet::DotnetProjectFacts,
    explicit_test_projects: &BTreeSet<PathBuf>,
) -> bool {
    facts.is_test || explicit_test_projects.contains(&facts.project_path)
}

fn project_config(root: &Path, project_path: &Path) -> String {
    slash_path(&relative_path(root, project_path))
}

#[derive(Default)]
pub(super) struct ScopedTests {
    pub(super) files: Vec<PathBuf>,
    pub(super) projects: BTreeSet<PathBuf>,
}

pub(super) fn project_fallback_tests(
    root: &Path,
    config: &NoMistakesConfig,
    trigger_file: &Path,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
    visible_paths: &[PathBuf],
) -> ScopedTests {
    let rel = relative_path(root, trigger_file);
    let trigger = no_mistakes::codebase::ts_resolver::normalize_path(&crate::config::resolve(
        root,
        Path::new(&rel),
    ));
    let configured = no_mistakes::codebase::dotnet::configured_projects(root, &config.tests.dotnet);
    let facts =
        no_mistakes::codebase::dotnet::collect_dotnet_facts(root, visible_paths, &configured);
    if facts.projects.is_empty() {
        return ScopedTests::default();
    }
    let explicit_test_projects = explicit_test_projects(root, config);

    let mut reverse_refs: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    for project in facts.projects.values() {
        for reference in &project.project_references {
            reverse_refs
                .entry(reference.clone())
                .or_default()
                .insert(project.project_path.clone());
        }
    }

    let mut queue = VecDeque::from([trigger]);
    let mut visited = BTreeSet::new();
    let mut test_project_configs = BTreeSet::new();
    while let Some(project_path) = queue.pop_front() {
        if !visited.insert(project_path.clone()) {
            continue;
        }
        if facts
            .projects
            .get(&project_path)
            .is_some_and(|project| project_is_test(project, &explicit_test_projects))
        {
            test_project_configs.insert(project_config(root, &project_path));
        }
        if let Some(referencing_projects) = reverse_refs.get(&project_path) {
            queue.extend(referencing_projects.iter().cloned());
        }
    }

    tests_with_target_configs(root, all_tests, discovered, test_project_configs)
}

pub(super) fn solution_fallback_tests(
    root: &Path,
    trigger_file: &Path,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
) -> ScopedTests {
    let rel = relative_path(root, trigger_file);
    if !no_mistakes::codebase::dotnet::is_solution_path(&rel) {
        return ScopedTests::default();
    }

    let solution_path = crate::config::resolve(root, trigger_file);
    let Ok(source) = std::fs::read_to_string(&solution_path) else {
        return ScopedTests::default();
    };
    let project_configs = no_mistakes::codebase::dotnet::parse_solution_projects_for_path(
        root,
        &solution_path,
        &source,
    )
    .unwrap_or_default()
    .into_iter()
    .map(|project| project.project)
    .collect::<Vec<_>>();
    tests_with_target_configs(root, all_tests, discovered, project_configs)
}

#[cfg(test)]
pub(super) fn parse_solution_projects(
    root: &Path,
    solution_dir: &Path,
    source: &str,
) -> Vec<String> {
    let fake_sln = solution_dir.join("solution.sln");
    no_mistakes::codebase::dotnet::parse_solution_projects_for_path(root, &fake_sln, source)
        .unwrap_or_default()
        .into_iter()
        .map(|project| project.project)
        .collect()
}

/// MSBuild's current Compile items cannot prove ownership of a removed file.
/// Seed every enclosing project, keeping the original path for attribution.
/// Explicit global fallback still covers linked files outside those projects.
pub(super) fn add_deleted_owners(
    scope: super::NativeFallbackScope<'_>,
    deleted: &[PathBuf],
    triggers: &mut BTreeMap<PathBuf, BTreeSet<PathBuf>>,
) -> bool {
    if scope.framework != super::TestFramework::Dotnet
        || scope.allow_full_suite_fallback
        || deleted.is_empty()
    {
        return false;
    }
    let Some(graph) = scope.graph else {
        return false;
    };
    let mut by_dir = BTreeMap::<_, Vec<_>>::new();
    for (project, _) in &graph.dotnet_configured_projects {
        if let Some(dir) = project.parent() {
            by_dir.entry(dir).or_default().push(project);
        }
    }
    let mut scoped = false;
    for path in deleted
        .iter()
        .filter(|p| p.extension().is_some_and(|ext| ext == "cs"))
    {
        let Some(extra) = triggers.get_mut(path) else {
            continue;
        };
        for dir in path.ancestors().skip(1) {
            if let Some(projects) = by_dir.get(dir) {
                extra.extend(projects.iter().copied().cloned());
                scoped = true;
            }
        }
    }
    scoped
}
