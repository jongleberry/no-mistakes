mod jest_docblock_projection;
impl PreparedTestProjects {
    /// Keep project ownership compact; the graph scans its existing file
    /// universe only when a traversal first requests test adjacency.
    #[doc(hidden)]
    pub fn vitest_setup_projects(
        &self,
    ) -> Vec<crate::codebase::dependencies::graph::VitestSetupProject> {
        self.plan_setup_projects(None, None)
    }

    /// Condition-dependent package targets belong only to test execution.
    /// `facts` is the graph build's shared fact map; preparation-time facts
    /// cover only what runner config parsing itself needed.
    #[doc(hidden)]
    pub fn plan_setup_projects(
        &self,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
        facts: Option<&dyn crate::codebase::dependencies::graph::TsFactLookup>,
    ) -> Vec<crate::codebase::dependencies::graph::VitestSetupProject> {
        let fallback = workspace.and_then(|_| self.default_vitest_project());
        let dependency_configs = self.prepared_projects(TestRunner::Playwright).unwrap_or_default()
            .iter().filter(|p| !p.playwright_dependencies.is_empty())
            .map(|p| &p.config).collect::<BTreeSet<_>>();
        [TestRunner::Vitest, TestRunner::Bun, TestRunner::Jest, TestRunner::Playwright]
            .into_iter()
            .flat_map(|runner| {
                let projects = match (runner, &fallback) {
                    (TestRunner::Vitest, Some(project)) => std::slice::from_ref(project),
                    _ => self.prepared_projects(runner).unwrap_or_default(),
                };
                let any_folder = if runner == TestRunner::Playwright {
                    projects.iter().map(|p| self.playwright_fallback_tests(p)).collect()
                } else {
                    self.any_folder_tests(projects)
                };
                projects.iter().zip(any_folder).enumerate().map(move |(index, (project, tests))| (runner, index, project, tests))
            })
            .filter_map(|(runner, index, project, any_folder_tests)| {
                let playwright_setup = (runner == TestRunner::Playwright && dependency_configs.contains(&project.config))
                    .then(|| crate::codebase::dependencies::graph::PlaywrightSetup {
                        name: project.runner_project_arg.clone().filter(|_| !project.playwright_name_unresolved),
                        dependencies: project.playwright_dependencies.clone(),
                        patterns: project.playwright_patterns.as_ref().or(project.directory_fallback.as_ref()).map(|p| p.patterns.clone()),
                        certain: project.matcher_warnings.is_empty() && project.directory_fallback.is_none(),
                    });
                let storage_state = project.playwright_storage_state.as_ref().map(|(paths, certain)| paths.iter().map(|path| {
                    let absolute = no_mistakes_invocation::RepoPath::resolve_os_path(&self.root, path);
                    crate::codebase::dependencies::graph::StorageState {
                        project: project.runner_project_arg.clone(),
                        file: crate::codebase::ts_resolver::normalize_path(&absolute),
                        certain: *certain && project.directory_fallback.is_none(),
                        projected_by_target: false,
                    }
                }).collect());
                let filter = runner_candidate_filter(runner, project).ok()?;
                let mut setups = project
                    .vitest_setup
                    .iter()
                    .filter(|setup| setup.specifier.is_some())
                    .flat_map(|setup| {
                        let field = setup.field;
                        setup
                            .resolved_path
                            .iter()
                            .flat_map(|path| {
                                let aliases = self.setup_link_aliases.get(path).into_iter().flatten();
                                std::iter::once(path).chain(aliases)
                            })
                            .chain(
                                (runner != TestRunner::Playwright && setup.resolved_path.is_none())
                                    .then_some(&setup.resolver_candidate_paths)
                                    .into_iter()
                                    .flatten(),
                            )
                            .cloned()
                            .map(move |path| (path, field))
                    })
                    .collect::<Vec<_>>();
                if matches!(runner, TestRunner::Bun | TestRunner::Playwright) {
                    if let Some(config) = &project.config {
                        setups.push((no_mistakes_invocation::RepoPath::resolve_os_path(&self.root, config), crate::codebase::dependencies::graph::VitestSetupField::SetupFiles));
                    }
                }
                setups.sort();
                setups.dedup();
                let linked_tests: std::collections::BTreeMap<PathBuf, (String, Vec<PathBuf>)> =
                    if self.linked_discovery_tests.is_empty() {
                        std::collections::BTreeMap::new()
                    } else {
                        self.linked_discovery_tests
                            .range((runner, index, PathBuf::new())..)
                            .take_while(|((r, i, _), _)| *r == runner && *i == index)
                            .map(|((_, _, path), value)| (path.clone(), value.clone()))
                            .collect()
                    };
                let projection = workspace
                    .filter(|_| matches!(runner, TestRunner::Vitest | TestRunner::Jest))
                    .and_then(|workspace| jest_docblock_projection::runner_mapper(runner, project, workspace));
                let needs_inventory = runner == TestRunner::Playwright || !setups.is_empty()
                    || !project.module_name_mapper.is_empty() || !linked_tests.is_empty();
                (projection.is_some() || needs_inventory).then(|| {
                    // Condition-only projects already receive all importers from
                    // the graph. Avoid a second inventory scan per project.
                    let files = if needs_inventory { self.discovery_files.as_slice() } else { &[] };
                    let mut tests: Vec<_> = files
                        .iter()
                        .filter(|path| {
                            let relative = crate::codebase::ts_source::relative_slash_path(
                                &self.root,
                                path,
                            );
                            filter.is_match(&relative) || any_folder_tests.contains(*path) || linked_tests.contains_key(*path)
                        })
                        .cloned()
                        .collect();
                    tests.sort();
                    tests.dedup();
                    // Deleting a project's last setup test still affects its dependents.
                    (projection.is_some() || playwright_setup.is_some() || !tests.is_empty()).then(|| crate::codebase::dependencies::graph::VitestSetupProject {
                        runner,
                        config: project.config.clone(),
                        scope: project.scope.clone(),
                        filter,
                        tests,
                        any_folder_tests,
                        setups,
                        storage_state,
                        playwright_setup,
                        runner_project: project.runner_project_arg.clone(),
                        needs_confirmation: runner == TestRunner::Playwright && (!project.matcher_warnings.is_empty() || !project.unproven_include.is_empty()),
                        module_name_mapper: self.bound_mappers.get(&(runner, index)).into_iter().flatten().cloned().chain(projection).collect(),
                        alias_replacements: if self.bound_mappers.get(&(runner, index)).is_some_and(|m| !m.is_empty()) {
                            project.module_name_mapper.iter().enumerate().filter_map(|(index, m)| Some((index, m.alias.clone()?))).collect()
                        } else {
                            Vec::new()
                        },
                        linked_tests,
                        jest_docblock: (runner == TestRunner::Jest)
                            .then(|| {
                                jest_docblock_projection::projection(
                                    workspace,
                                    project,
                                    facts,
                                    &self.discovery_files,
                                    &self.graph_facts,
                                )
                            })
                            .flatten(),
                    })
                }).flatten()
            })
            .collect()
    }

    /// For each project, the tests that it only can own because its `root` was not read.
    fn any_folder_tests(&self, projects: &[ConfigProject]) -> Vec<BTreeSet<PathBuf>> {
        let owners = any_folder::owners(&self.root, &self.discovery_files, projects, || {
            let playwright = self.projects_if_prepared(TestRunner::Playwright);
            reserved::certain_tests(
                &self.root,
                &self.discovery_files,
                TestRunner::Playwright,
                playwright.unwrap_or_default(),
            )
        });
        let mut tests = vec![BTreeSet::new(); projects.len()];
        for (path, indexes) in owners.unwrap_or_default() {
            for index in indexes {
                tests[index].insert(path.clone());
            }
        }
        tests
    }

    // An unknown testDir leaves no confirmed include globs. A test can still
    // match relative to any ancestor, including a custom testMatch suffix.
    fn playwright_fallback_tests(&self, project: &ConfigProject) -> BTreeSet<PathBuf> {
        let Some(directory) = project.directory_fallback.as_ref()
            .filter(|_| project.config.is_some() || project.playwright_storage_state.is_some() || !project.vitest_setup.is_empty()) else {
            return BTreeSet::new();
        };
        let patterns = &directory.patterns;
        let include = &patterns.test_match;
        let globs = ProjectTestFilter::from_patterns(&include.globs, &[]).ok();
        self.discovery_files.iter().filter(|path| {
            if !patterns.may_match(path) {
                return false;
            }
            let rel = crate::codebase::ts_source::relative_slash_path(&self.root, path);
            include.regex_matches(path)
                || (!include.warnings.is_empty() && filters::fallback_test_path(&rel))
                || globs.as_ref().is_some_and(|filter| {
                    filter.is_match(&rel) || rel.match_indices('/').any(|(i, _)| filter.is_match(&rel[i + 1..]))
                })
        }).cloned().collect()
    }
}

impl PreparedTestProjects {
    fn default_vitest_project(&self) -> Option<ConfigProject> {
        self.prepared_projects(TestRunner::Vitest)?.is_empty().then(|| ConfigProject {
            include: crate::integration_tests::test_config::vitest::default_include(),
            ..Default::default()
        })
    }
}
