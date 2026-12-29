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
        Self {
            root,
            config,
            runner,
            visible_paths,
            tsconfig,
            swift_facts: None,
        }
    }

    fn with_swift_facts(
        mut self,
        swift_facts: Option<&'a crate::codebase::swift::SwiftFactMap>,
    ) -> Self {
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

// Expand only the candidate list. The runner still decides which paths are tests.
fn runner_candidates<'a>(
    request: DiscoveryRequest<'_>,
    files: &'a [PathBuf],
) -> std::borrow::Cow<'a, [PathBuf]> {
    let filesystem = &request.config.filesystem;
    if !filesystem.follow_build_output
        || !matches!(
            request.runner,
            TestRunner::Vitest
                | TestRunner::Jest
                | TestRunner::Playwright
                | TestRunner::Bun
                | TestRunner::Node
        )
    {
        return std::borrow::Cow::Borrowed(files);
    }
    let mut extra = crate::codebase::ts_source::build_output_candidates(
        request.root,
        request.visible_paths,
        &filesystem.skip_directories,
    )
    .peekable();
    if extra.peek().is_none() {
        return std::borrow::Cow::Borrowed(files);
    }
    let mut expanded = files.to_vec();
    expanded.extend(extra.cloned());
    expanded.sort();
    expanded.dedup();
    std::borrow::Cow::Owned(expanded)
}

fn discover_from_projects_from_files(
    request: DiscoveryRequest<'_>,
    projects: Vec<ConfigProject>,
    prepared_reserved_projects: Option<Vec<ConfigProject>>,
    files: &[PathBuf],
) -> Result<DiscoveredTests> {
    let candidates = runner_candidates(request, files);
    let files = candidates.as_ref();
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
        .map(|project| Ok((project, runner_candidate_filter(request.runner, project)?)))
        .collect::<Result<Vec<_>>>()?;
    let any_folder = any_folder::owners(request.root, files, &projects, || {
        reserved::runner_reserved_tests_from_visible(
            request.root,
            request.config,
            request.runner,
            files,
            prepared_reserved_projects.clone(),
            request.visible_paths,
            request.tsconfig,
        )
    })?;
    let mut additional_configs = BTreeMap::<PathBuf, Vec<_>>::new();
    let mut project_scoped_paths = BTreeSet::new();
    for path in files {
        let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
        if crate::codebase::testing_analysis::snapshot_files::is_snapshot_path(&rel) {
            continue;
        }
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
                    || (project.matcher_warnings.is_empty()
                        && project.unproven_include.is_empty())
                    || filter.matches_after_fallback(&rel);
                matched.push((index, *project, confirmed));
            }
        }
        let possible = any_folder.get(path).into_iter().flatten();
        matched.extend(possible.map(|&index| (index, &projects[index], false)));
        let mut matched_targets = BTreeSet::new();
        for (index, project, confirmed) in owning_projects(&matched) {
            if !confirmed {
                matcher_fallback_projects_by_path
                    .entry(path.clone())
                    .or_default()
                    .push(index);
            }
            if let (Some(command), Some(input)) = (project.command_config(), project.additional_config()) {
                use crate::codebase::testing_analysis::discovered_tests::AdditionalConfig;
                additional_configs.entry(path.clone()).or_default().push(AdditionalConfig {
                    command: command.to_owned(),
                    project: project.runner_project_arg.clone(),
                    path: input.to_owned(),
                });
            }
            swift_projects::xcode::insert_project_targets(
                &request,
                files,
                project,
                &rel,
                &mut matched_targets,
            );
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
    discovered.additional_configs = additional_configs;
    discovered.matcher_fallback_projects_by_path = matcher_fallback_projects_by_path;
    targets::narrow_filters(request.root, request.runner, &mut discovered)?;
    Ok(discovered)
}

include!("discover_fallback.rs");
