impl PreparedTestProjects {
    /// Keep project ownership compact; the graph scans its existing file
    /// universe only when a traversal first requests test adjacency.
    pub(crate) fn vitest_setup_projects(
        &self,
    ) -> Vec<crate::codebase::dependencies::graph::VitestSetupProject> {
        [TestRunner::Vitest, TestRunner::Bun, TestRunner::Jest]
            .into_iter()
            .flat_map(|runner| self.prepared_projects(runner).into_iter().flatten().map(move |project| (runner, project)))
            .filter_map(|(runner, project)| {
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
                (!setups.is_empty() || !project.module_name_mapper.is_empty()).then(|| {
                    let tests: Vec<_> = self
                        .discovery_files
                        .iter()
                        .filter(|path| {
                            let relative = crate::codebase::ts_source::relative_slash_path(
                                &self.root,
                                path,
                            );
                            filter.is_match(&relative)
                        })
                        .cloned()
                        .collect();
                    (!tests.is_empty()).then(|| crate::codebase::dependencies::graph::VitestSetupProject {
                        runner,
                        config: project.config.clone(),
                        scope: project.scope.clone(),
                        filter,
                        tests,
                        setups,
                        module_name_mapper: project.module_name_mapper.clone(),
                    })
                }).flatten()
            })
            .collect()
    }
}
