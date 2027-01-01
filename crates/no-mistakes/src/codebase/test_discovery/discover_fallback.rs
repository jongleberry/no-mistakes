struct ProjectDiscoveryState<'a> {
    files: &'a [PathBuf],
    targets_by_path: BTreeMap<PathBuf, BTreeSet<TestExecutionTarget>>,
    project_scoped_paths: BTreeSet<PathBuf>,
    swift_target_root_paths: BTreeSet<PathBuf>,
    authoritative_projects: bool,
    swift_fallback: Option<swift_projects::fallback::SwiftFallbackScope>,
}

fn discover_with_fallback(
    request: DiscoveryRequest<'_>,
    state: ProjectDiscoveryState<'_>,
    prepared_reserved_projects: Option<Vec<ConfigProject>>,
) -> DiscoveredTests {
    let ProjectDiscoveryState {
        files, mut targets_by_path, project_scoped_paths, swift_target_root_paths, authoritative_projects, swift_fallback,
    } = state;
    if authoritative_projects {
        return to_discovered(targets_by_path, false);
    }
    let runner_reserved_tests = reserved::runner_reserved_tests_from_visible(
        request.root, request.config, request.runner, files,
        prepared_reserved_projects, request.visible_paths, request.tsconfig,
    );
    let exclude_dist = request.runner == TestRunner::Vitest
        && request.config.filesystem.follow_build_output
        && crate::integration_tests::test_config::vitest::defaults::excludes_dist(request.root);
    let secondary = secondary_config_dirs(request);
    let mut used_fallback = false;
    let mut unconfigured_swift_tests = Vec::new();
    for path in files {
        if targets_by_path.contains_key(path)
            || project_scoped_paths.contains(path)
            || runner_reserved_tests.contains(path)
        {
            continue;
        }
        let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
        if exclude_dist && rel.split('/').any(|component| component == "dist") { continue; }
        let in_swift_target_root = swift_target_root_paths.contains(path);
        let matched = !in_swift_target_root && (filters::fallback_runner_match(request.runner, &rel) || (type_test_name(&rel) && path.ancestors().any(|dir| secondary.contains(dir))));
        if request.runner == TestRunner::Swift {
            if !swift_projects::fallback::allow_fallback(swift_fallback.as_ref(), path, &rel, matched, in_swift_target_root, &mut unconfigured_swift_tests) { continue; }
        } else if !matched { continue; }
        used_fallback = true;
        targets_by_path.entry(path.clone()).or_default()
            .insert(targets::target_for(request.runner, None, false, None, &rel));
    }
    if request.runner == TestRunner::Rails {
        let roots = lang_projects::rails_roots(request.visible_paths);
        used_fallback = false;
        targets_by_path.retain(|path, targets| {
            let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
            let normalized = crate::codebase::ts_resolver::normalize_path(path);
            let rails = normalized.ancestors().any(|dir| roots.contains(dir));
            if !rel.ends_with("_spec.rb") {
                // Standalone suites already matched their configured glob or
                // the fallback basename rule. Rails apps require the suffix.
                if rails && !rel.ends_with("_test.rb") {
                    return false;
                }
                if !rails {
                    minitest_commands(request.root, &rel, targets);
                }
            }
            used_fallback |= targets.iter().any(|target| target.config.is_none());
            true
        });
    }
    let mut discovered = to_discovered(targets_by_path, used_fallback);
    discovered.unconfigured_swift_tests = unconfigured_swift_tests;
    discovered
}

fn minitest_base<'a>(root: &Path, rel: &'a str, config: Option<&str>) -> Option<&'a str> {
    // Prefer the first test directory below the suite, even for test/engine/test.
    let local = config
        .and_then(|entry| {
            let suite = lang_projects::normalized_root(root, entry);
            let prefix = crate::codebase::ts_source::relative_slash_path(root, &suite);
            rel.strip_prefix(&prefix)?.strip_prefix('/')
        })
        .unwrap_or(rel);
    let file = local
        .strip_prefix("test/")
        .or_else(|| local.split_once("/test/").map(|(_, file)| file))
        // The suite can start at or inside its owning test directory.
        .or_else(|| rel.rsplit_once("/test/").map(|(_, file)| file))
        .or_else(|| rel.strip_prefix("test/"))?;
    rel.strip_suffix(file)?.strip_suffix("test/")
}

fn minitest_commands(root: &Path, rel: &str, targets: &mut BTreeSet<TestExecutionTarget>) {
    *targets = std::mem::take(targets)
        .into_iter()
        .map(|mut target| {
            let Some(base) = minitest_base(root, rel, target.config.as_deref()) else {
                return target;
            };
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

fn suite_filter(
    runner: TestRunner,
    suite: &no_mistakes_testing_engine::vitest_project_merge::SuitePatterns,
) -> Result<ProjectTestFilter> {
    if runner == TestRunner::Rails {
        ProjectTestFilter::minitest(&suite.include, &suite.exclude)
    } else {
        ProjectTestFilter::vitest(&suite.include, &suite.exclude, &[])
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
                    project_filters.push(suite_filter(runner, suite)?);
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
) -> (bool, bool, bool, bool) {
    let (mut scoped, mut swift_root) = (false, false);
    for filter in project_filters {
        if !filter.includes(rel) {
            if runner == TestRunner::Swift {
                match swift_projects::fallback::swift_target_covers(project, filter, rel) {
                    Some(true) => scoped = true,
                    Some(false) => swift_root = true,
                    None => {}
                }
            }
            continue;
        }
        scoped = true;
        if !filter.excludes(rel) {
            let confirmed = runner == TestRunner::Jest
                || (project.matcher_warnings.is_empty() && project.unproven_include.is_empty())
                || filter.matches_after_fallback(rel);
            return (true, false, true, confirmed);
        }
    }
    (scoped, swift_root, false, false)
}

fn type_test_name(rel: &str) -> bool {
    let Some((stem, ext)) = rel.rsplit_once('.') else {
        return false;
    };
    (stem.ends_with(".test-d") || stem.ends_with(".spec-d"))
        && matches!(
            ext.strip_prefix(['m', 'c']).unwrap_or(ext),
            "js" | "jsx" | "ts" | "tsx"
        )
}
