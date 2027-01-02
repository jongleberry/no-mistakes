impl<'a> DiscoveryRequest<'a> {
    fn new(
        root: &'a Path,
        config: &'a NoMistakesConfig,
        runner: TestRunner,
        visible_paths: &'a [PathBuf],
        tsconfig: &'a crate::codebase::ts_resolver::TsConfig,
    ) -> Self {
        Self { root, config, runner, visible_paths, tsconfig, swift_facts: None, sources: None, linked_tests: None, retain_lang_facts: false, go_module_boundaries: None }
    }

    fn with_sources(mut self, sources: Option<&'a crate::codebase::ts_source::SourceStore>) -> Self {
        self.sources = sources;
        self
    }

    fn with_swift_facts(mut self, swift_facts: Option<&'a crate::codebase::swift::SwiftFactMap>) -> Self {
        self.swift_facts = swift_facts;
        self
    }

    fn with_linked_tests(mut self, linked_tests: Option<&'a linked_discovery::LinkedTestMap>) -> Self {
        self.linked_tests = linked_tests;
        self
    }
    fn with_lang_facts(mut self, retain: bool) -> Self { self.retain_lang_facts = retain; self }
    fn with_go_module_boundaries(mut self, boundaries: Option<&'a crate::codebase::lang_frontends::GoModuleBoundaries>) -> Self { self.go_module_boundaries = boundaries; self }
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
    let project_count = projects.len();
    let candidates = runner_candidates(request, files);
    let files = candidates.as_ref();
    let mut targets_by_path: BTreeMap<PathBuf, BTreeSet<TestExecutionTarget>> = BTreeMap::new();
    let mut matcher_fallback_projects_by_path: BTreeMap<PathBuf, Vec<usize>> = BTreeMap::new();
    // An inferred default cannot rule out other configs; keep filename fallback.
    let vitest = &request.config.tests.vitest;
    let inferred = request.runner == TestRunner::Vitest
        && vitest.configs.is_none()
        && !vitest.working_directories.is_empty();
    let swift_fallback = (request.runner == TestRunner::Swift)
        .then(|| swift_projects::fallback::SwiftFallbackScope::for_request(&request, &projects));
    let authoritative_projects = match request.runner {
        TestRunner::Vitest => !projects.is_empty() && !inferred,
        TestRunner::Playwright | TestRunner::Dotnet => !projects.is_empty(),
        // Jest never auto-discovers `jest.config.*` or invents a default suite.
        TestRunner::Bun | TestRunner::Node | TestRunner::Jest => true,
        _ => false,
    };
    let compiled = compile_discovery_projects(request.runner, &projects)?;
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
    let mut swift_target_root_paths = BTreeSet::new();
    let linked_tests = request.linked_tests.filter(|m| !m.is_empty());
    let go_scope = go_commands::ProjectScope::new(&request, &projects);
    for path in files {
        let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
        if crate::codebase::testing_analysis::snapshot_files::is_snapshot_path(&rel) {
            continue;
        }
        let go_file = go_scope.for_path(path);
        let mut matched = Vec::new();
        for (index, (project, filters)) in compiled.iter().enumerate() {
            if !go_scope.in_project(go_file.as_ref(), index) { continue; }
            let (scoped, swift_root, is_match, confirmed) = match_compiled_project(request.runner, project, filters, &rel);
            if scoped && !inferred { project_scoped_paths.insert(path.clone()); }
            else if swift_root && !inferred { swift_target_root_paths.insert(path.clone()); }
            if is_match {
                matched.push((index, *project, confirmed));
            } else if linked_tests.is_some_and(|m| m.contains_key(&(request.runner, index, path.clone()))) {
                if !inferred { project_scoped_paths.insert(path.clone()); }
                matched.push((index, *project, true));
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
            if let Some(command) = project.command_config() {
                use crate::codebase::testing_analysis::discovered_tests::AdditionalConfig;
                let transforms = project.jest.as_ref().and_then(|j| j.transform_inputs.get(path)).map(|inputs| &inputs.files);
                for input in project.additional_configs().into_iter().chain(transforms.into_iter().flatten().map(String::as_str)) {
                    additional_configs
                        .entry(path.clone())
                        .or_default()
                        .push(AdditionalConfig {
                            command: command.to_owned(),
                            project: project.runner_project_arg.clone(),
                            path: input.to_owned(),
                        });
                }
            }
            let target_rel = linked_tests
                .and_then(|m| m.get(&(request.runner, index, path.clone())))
                .map_or(rel.as_str(), |(alias, _)| alias.as_str());
            swift_projects::xcode::insert_project_targets(
                &request, files, project, target_rel, &mut matched_targets,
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
            files, targets_by_path, project_scoped_paths, swift_target_root_paths, authoritative_projects, swift_fallback,
        },
        prepared_reserved_projects,
    );
    discovered.additional_configs = additional_configs;
    discovered.matcher_fallback_projects_by_path = matcher_fallback_projects_by_path;
    discovered.project_count = project_count;
    class_support::split(request, &mut discovered);
    targets::narrow_filters(request, &mut discovered)?;
    if request.runner == TestRunner::Dart {
        retain_proven_dart_suites(request, &mut discovered);
    }
    Ok(discovered)
}

include!("discover_fallback.rs");
