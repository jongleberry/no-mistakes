struct ProjectDiscoveryState<'a> {
    files: &'a [PathBuf],
    targets_by_path: BTreeMap<PathBuf, BTreeSet<TestExecutionTarget>>,
    project_scoped_paths: BTreeSet<PathBuf>,
    authoritative_projects: bool,
    package_dirs: BTreeSet<&'a Path>,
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
        package_dirs,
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
        if filters::fallback_runner_match(request.runner, &rel)
            && (package_dirs.is_empty() || !Path::new(&rel).ancestors().any(|dir| package_dirs.contains(dir)))
        {
            used_fallback = true;
            targets_by_path
                .entry(path.clone())
                .or_default()
                .insert(targets::target_for(request.runner, None, false, None, &rel));
        }
    }
    if request.runner == TestRunner::Rails {
        let roots = lang_projects::rails_roots(request.visible_paths);
        used_fallback = false;
        targets_by_path.retain(|path, targets| {
            let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
            let normalized = crate::codebase::ts_resolver::normalize_path(path);
            let rails = normalized.ancestors().any(|dir| roots.contains(dir));
            if !rel.ends_with("_spec.rb") {
                if !rel.ends_with("_test.rb") && (rails || !filters::minitest_prefix(&rel)) {
                    return false;
                }
                if !rails {
                    minitest_commands(&rel, targets);
                }
            }
            used_fallback |= targets.iter().any(|target| target.config.is_none());
            true
        });
    }
    to_discovered(targets_by_path, used_fallback)
}

fn minitest_commands(rel: &str, targets: &mut BTreeSet<TestExecutionTarget>) {
    let Some(base) = rel
        .strip_prefix("test/")
        .map(|_| String::new())
        .or_else(|| rel.split_once("/test/").map(|(dir, _)| format!("{dir}/")))
    else {
        return;
    };
    *targets = std::mem::take(targets)
        .into_iter()
        .map(|mut target| {
            // Plans batch files. Ruby otherwise treats every path after the first
            // as an argument to the first script.
            target.base_command = vec![
                "ruby".into(),
                format!("-I{base}lib"),
                format!("-I{base}test"),
                "-e".into(),
                "ARGV.shift(ARGV.length).each { |path| require File.expand_path(path) }".into(),
                "--".into(),
            ];
            target
        })
        .collect();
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

fn compile_discovery_projects(
    runner: TestRunner,
    projects: &[ConfigProject],
) -> Result<Vec<(&ConfigProject, Vec<ProjectTestFilter>)>> {
    projects
        .iter()
        .map(|project| {
            let mut project_filters = vec![runner_candidate_filter(runner, project)?];
            if runner == TestRunner::Rails {
                for suite in &project.additional_suites {
                    project_filters
                        .push(ProjectTestFilter::from_patterns(&suite.include, &suite.exclude)?);
                }
            }
            Ok((project, project_filters))
        })
        .collect()
}

fn match_compiled_project(
    runner: TestRunner,
    project: &ConfigProject,
    project_filters: &[ProjectTestFilter],
    rel: &str,
) -> (bool, bool, bool) {
    let mut scoped = false;
    for filter in project_filters {
        if !filter.includes(rel) {
            if runner == TestRunner::Swift && filters::swift_target_covers(project, filter, rel) {
                scoped = true;
            }
            continue;
        }
        scoped = true;
        if !filter.excludes(rel) {
            let confirmed = runner == TestRunner::Jest
                || (project.matcher_warnings.is_empty() && project.unproven_include.is_empty())
                || filter.matches_after_fallback(rel);
            return (true, true, confirmed);
        }
    }
    (scoped, false, false)
}

fn inferred_vitest_dirs<'a>(
    request: &DiscoveryRequest<'_>,
    projects: &'a [ConfigProject],
) -> BTreeSet<&'a Path> {
    if request.runner != TestRunner::Vitest || request.config.tests.vitest.configs.is_some() {
        return BTreeSet::new();
    }
    projects
        .iter()
        .filter_map(|project| Path::new(project.config.as_deref()?).parent())
        .filter(|dir| !dir.as_os_str().is_empty())
        .collect()
}
