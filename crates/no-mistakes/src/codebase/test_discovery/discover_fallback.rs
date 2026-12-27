struct ProjectDiscoveryState<'a> {
    files: &'a [PathBuf],
    targets_by_path: BTreeMap<PathBuf, BTreeSet<TestExecutionTarget>>,
    project_scoped_paths: BTreeSet<PathBuf>,
    authoritative_projects: bool,
}

fn discover_with_fallback(
    request: DiscoveryRequest<'_>,
    state: ProjectDiscoveryState<'_>,
    prepared_reserved_projects: Option<Vec<ConfigProject>>,
) -> DiscoveredTests {
    let ProjectDiscoveryState {
        files,
        mut targets_by_path,
        project_scoped_paths,
        authoritative_projects,
    } = state;
    if authoritative_projects {
        return to_discovered(targets_by_path, false);
    }
    let runner_reserved_tests = reserved::runner_reserved_tests_from_visible(
        request.root,
        request.config,
        request.runner,
        files,
        prepared_reserved_projects,
        request.visible_paths,
        request.tsconfig,
    );
    let exclude_dist = request.runner == TestRunner::Vitest
        && request.config.filesystem.follow_build_output
        && crate::integration_tests::test_config::vitest::defaults::excludes_dist(request.root);
    let mut used_fallback = false;
    for path in files {
        if targets_by_path.contains_key(path)
            || project_scoped_paths.contains(path)
            || runner_reserved_tests.contains(path)
        {
            continue;
        }
        let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
        if exclude_dist && rel.split('/').any(|component| component == "dist") {
            continue;
        }
        if filters::fallback_runner_match(request.runner, &rel) {
            used_fallback = true;
            targets_by_path
                .entry(path.clone())
                .or_default()
                .insert(targets::target_for(request.runner, None, false, None, &rel));
        }
    }
    to_discovered(targets_by_path, used_fallback)
}

fn to_discovered(
    targets_by_path: BTreeMap<PathBuf, BTreeSet<TestExecutionTarget>>,
    used_fallback: bool,
) -> DiscoveredTests {
    DiscoveredTests {
        tests: targets_by_path.keys().cloned().collect(),
        targets_by_path: targets_by_path
            .into_iter()
            .map(|(path, targets)| (path, targets.into_iter().collect()))
            .collect(),
        used_fallback,
        ..Default::default()
    }
}
