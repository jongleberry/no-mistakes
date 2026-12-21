use crate::integration_tests::types::ConfigProject;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
struct DiscoveryRequest<'a> {
    root: &'a Path,
    config: &'a NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &'a [PathBuf],
    tsconfig: &'a crate::codebase::ts_resolver::TsConfig,
    swift_facts: Option<&'a crate::codebase::swift::SwiftFactMap>,
}

impl<'a> DiscoveryRequest<'a> {
    fn new(
        root: &'a Path,
        config: &'a NoMistakesConfig,
        runner: TestRunner,
        visible_paths: &'a [PathBuf],
        tsconfig: &'a crate::codebase::ts_resolver::TsConfig,
    ) -> Self {
        Self { root, config, runner, visible_paths, tsconfig, swift_facts: None }
    }

    fn with_swift_facts(mut self, swift_facts: Option<&'a crate::codebase::swift::SwiftFactMap>) -> Self {
        self.swift_facts = swift_facts;
        self
    }
}

fn discover_from_projects_from_visible(
    request: DiscoveryRequest<'_>,
    projects: Vec<ConfigProject>,
    prepared_reserved_projects: Option<Vec<ConfigProject>>,
) -> Result<DiscoveredTests> {
    let files = crate::codebase::ts_source::discover_files_from_visible(
        request.root,
        &request.config.filesystem.skip_directories,
        request.visible_paths,
    );
    discover_from_projects_from_files(request, projects, prepared_reserved_projects, &files)
}

fn discover_from_projects_from_files(
    request: DiscoveryRequest<'_>,
    projects: Vec<ConfigProject>,
    prepared_reserved_projects: Option<Vec<ConfigProject>>,
    files: &[PathBuf],
) -> Result<DiscoveredTests> {
    let mut targets_by_path: BTreeMap<PathBuf, BTreeSet<TestExecutionTarget>> = BTreeMap::new();
    let mut matcher_fallback_projects_by_path: BTreeMap<PathBuf, Vec<usize>> = BTreeMap::new();
    let authoritative_projects = match request.runner {
        TestRunner::Vitest | TestRunner::Playwright | TestRunner::Dotnet => !projects.is_empty(),
        // Jest never auto-discovers `jest.config.*`. Recovered configs, an
        // explicit empty `tests.jest.configs` list, and filename fallback
        // must not invent a default-on suite.
        TestRunner::Bun => true,
        TestRunner::Node => true,
        TestRunner::Jest => true,
        _ => false,
    };
    let compiled = projects
        .iter()
        .map(|project| Ok((project, compile_project_filter(project)?)))
        .collect::<Result<Vec<_>>>()?;
    let mut project_scoped_paths = BTreeSet::new();
    for path in files {
        let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
        let mut matched = Vec::new();
        for (index, (project, filter)) in compiled.iter().enumerate() {
            if !filter.includes(&rel) {
                if request.runner == TestRunner::Swift
                    && filters::swift_target_covers(project, filter, &rel)
                {
                    project_scoped_paths.insert(path.clone());
                }
                continue;
            }
            project_scoped_paths.insert(path.clone());
            if !filter.excludes(&rel) {
                let confirmed = request.runner == TestRunner::Jest
                    || project.matcher_warnings.is_empty()
                    || filter.matches_after_fallback(&rel);
                matched.push((index, *project, confirmed));
            }
        }
        let mut matched_targets = BTreeSet::new();
        for (index, project, confirmed) in owning_projects(&matched) {
            if !confirmed {
                matcher_fallback_projects_by_path
                    .entry(path.clone())
                    .or_default()
                    .push(index);
            }
            let xcode = (request.runner == TestRunner::Swift)
                .then(|| swift_projects::xcode::resolve_xcode_target_args(
                    request.root, request.config, files, request.swift_facts, project.config.as_deref(), project.runner_project_arg.as_deref(),
                ))
                .flatten();
            matched_targets.insert(targets::target_for_with_options(
                request.runner, project.config.as_deref(), project.workspace, project.runner_project_arg.as_deref(),
                &rel, swift_base(request.config, request.runner, project.config.as_deref()), xcode.as_ref(),
            ));
        }
        if !matched_targets.is_empty() {
            targets_by_path
                .entry(path.clone())
                .or_default()
                .extend(matched_targets);
        }
    }
    let mut discovered = discover_with_fallback(
        request,
        ProjectDiscoveryState {
            files,
            targets_by_path,
            project_scoped_paths,
            authoritative_projects,
        },
        prepared_reserved_projects,
    );
    discovered.matcher_fallback_projects_by_path = matcher_fallback_projects_by_path;
    Ok(discovered)
}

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
    let mut used_fallback = false;
    for path in files {
        if targets_by_path.contains_key(path)
            || project_scoped_paths.contains(path)
            || runner_reserved_tests.contains(path)
        {
            continue;
        }
        let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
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

fn swift_base<'a>(
    config: &'a NoMistakesConfig,
    runner: TestRunner,
    package: Option<&str>,
) -> Option<&'a [String]> {
    if runner != TestRunner::Swift {
        return None;
    }
    config.tests.swift.base_command_for(package?)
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
