impl PreparedTestProjects {
    /// Keep project ownership compact; the graph scans its existing file
    /// universe only when a traversal first requests test adjacency.
    pub(crate) fn vitest_setup_projects(
        &self,
    ) -> Vec<crate::codebase::dependencies::graph::VitestSetupProject> {
        let has_storage = self.prepared_projects(TestRunner::Playwright).unwrap_or_default()
            .iter().any(|p| p.playwright_storage_state.is_some());
        let dependency_configs = self.prepared_projects(TestRunner::Playwright).unwrap_or_default()
            .iter().filter(|p| !p.playwright_dependencies.is_empty())
            .map(|p| &p.config).collect::<BTreeSet<_>>();
        [TestRunner::Vitest, TestRunner::Bun, TestRunner::Jest, TestRunner::Playwright]
            .into_iter()
            .flat_map(|runner| {
                let projects = self.prepared_projects(runner).unwrap_or_default();
                let any_folder = if runner == TestRunner::Playwright {
                    projects.iter().map(|p| self.storage_fallback_tests(p)).collect()
                } else {
                    self.any_folder_tests(projects)
                };
                projects.iter().zip(any_folder).map(move |(project, tests)| (runner, project, tests))
            })
            .filter_map(|(runner, project, any_folder_tests)| {
                let playwright_setup = (runner == TestRunner::Playwright && dependency_configs.contains(&project.config))
                    .then(|| crate::codebase::dependencies::graph::PlaywrightSetup {
                        name: project.runner_project_arg.clone(),
                        dependencies: project.playwright_dependencies.clone(),
                        patterns: project.playwright_patterns.as_ref().or(project.directory_fallback.as_ref()).map(|p| p.patterns.clone()),
                        certain: project.matcher_warnings.is_empty() && project.directory_fallback.is_none(),
                    });
                // A nested config without storage can still own a broad config's matches.
                if runner == TestRunner::Playwright && !has_storage && dependency_configs.is_empty() {
                    return None;
                }
                let storage_state = project.playwright_storage_state.as_ref().map(|(paths, certain)| paths.iter().map(|path| {
                    let absolute = no_mistakes_invocation::RepoPath::resolve_os_path(&self.root, path);
                    crate::codebase::dependencies::graph::StorageState {
                        project: project.runner_project_arg.clone(),
                        file: crate::codebase::ts_resolver::normalize_path(&absolute),
                        certain: *certain && project.directory_fallback.is_none(),
                    }
                }).collect());
                let filter = compile_candidate_filter(project).ok()?;
                let mut setups = project
                    .vitest_setup
                    .iter()
                    .filter(|setup| setup.specifier.is_some())
                    .flat_map(|setup| {
                        let field = match setup.field {
                            crate::integration_tests::types::VitestSetupField::SetupFiles => {
                                crate::codebase::dependencies::graph::VitestSetupField::SetupFiles
                            }
                            crate::integration_tests::types::VitestSetupField::GlobalSetup => {
                                crate::codebase::dependencies::graph::VitestSetupField::GlobalSetup
                            }
                            crate::integration_tests::types::VitestSetupField::GlobalTeardown => {
                                crate::codebase::dependencies::graph::VitestSetupField::GlobalTeardown
                            }
                            crate::integration_tests::types::VitestSetupField::SetupFilesAfterEnv => {
                                crate::codebase::dependencies::graph::VitestSetupField::SetupFilesAfterEnv
                            }
                        };
                        setup
                            .resolved_path
                            .iter()
                            .chain(
                                setup
                                    .resolved_path
                                    .is_none()
                                    .then_some(&setup.resolver_candidate_paths)
                                    .into_iter()
                                    .flatten(),
                            )
                            .cloned()
                            .map(move |path| (path, field))
                    })
                    .collect::<Vec<_>>();
                if runner == TestRunner::Bun {
                    if let Some(config) = &project.config {
                        setups.push((self.root.join(config), crate::codebase::dependencies::graph::VitestSetupField::SetupFiles));
                    }
                }
                setups.sort();
                setups.dedup();
                (runner == TestRunner::Playwright || !setups.is_empty() || !project.module_name_mapper.is_empty()).then(|| {
                    let tests: Vec<_> = self
                        .discovery_files
                        .iter()
                        .filter(|path| {
                            let relative = crate::codebase::ts_source::relative_slash_path(
                                &self.root,
                                path,
                            );
                            filter.is_match(&relative) || any_folder_tests.contains(*path)
                        })
                        .cloned()
                        .collect();
                    // Deleting a project's last setup test still affects its dependents.
                    (playwright_setup.is_some() || !tests.is_empty()).then(|| crate::codebase::dependencies::graph::VitestSetupProject {
                        runner,
                        config: project.config.clone(),
                        scope: project.scope.clone(),
                        filter,
                        tests,
                        any_folder_tests,
                        setups,
                        playwright_setup,
                        storage_state,
                        needs_confirmation: runner == TestRunner::Playwright && (!project.matcher_warnings.is_empty() || !project.unproven_include.is_empty()),
                        module_name_mapper: project.module_name_mapper.clone(),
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
    fn storage_fallback_tests(&self, project: &ConfigProject) -> BTreeSet<PathBuf> {
        let Some(directory) = project.directory_fallback.as_ref()
            .filter(|_| project.playwright_storage_state.is_some()) else {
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
