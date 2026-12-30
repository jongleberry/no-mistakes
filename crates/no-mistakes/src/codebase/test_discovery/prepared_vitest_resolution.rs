use crate::integration_tests::test_config::jest::mapper::BoundMapper;

impl PreparedTestProjects {
    /// Jest applies list-wide hooks only when the list is the root config.
    /// Choose it before discovery so config and source edits share one target.
    pub(crate) fn launch_changed_jest_lists(&mut self, files: &[PathBuf]) {
        use crate::integration_tests::project_config::resolve_config_path;
        use no_mistakes_testing_engine::vitest_project_merge::RunConfig;

        let Some(Ok(projects)) = self.projects.get_mut(&TestRunner::Jest) else {
            return;
        };
        let changed: crate::fx::FxHashSet<_> = files.iter().collect();
        for project in projects {
            if let Some(RunConfig::AlsoReads(list)) = &project.run_config {
                if changed.contains(&resolve_config_path(&self.root, list)) {
                    project.run_config = Some(RunConfig::LaunchWith(list.clone()));
                }
            }
        }
    }

    pub(crate) fn jest_mappers(&self) -> Vec<BoundMapper> {
        self.bound_mappers
            .iter()
            .filter(|((runner, _), _)| *runner == TestRunner::Jest)
            .flat_map(|(_, variants)| variants.iter().cloned())
            .collect()
    }

    /// Re-resolve setup modules after parsed project scopes seed the final
    /// importer-scoped catalog. Runner config source/AST facts remain cached;
    /// this only refreshes resolver-derived setup paths and candidates.
    pub(crate) fn reresolve_vitest_setups(
        &mut self,
        root: &std::path::Path,
        catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
        visible_paths: &[std::path::PathBuf],
        workspace: &crate::codebase::workspaces::IndexedWorkspaceMap,
        sources: std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    ) {
        let runners = [
            TestRunner::Vitest,
            TestRunner::Bun,
            TestRunner::Jest,
            TestRunner::Playwright,
        ];
        if !runners.into_iter().any(|runner| {
            self.projects
                .get(&runner)
                .and_then(|projects| projects.as_ref().ok())
                .is_some_and(|projects| {
                    projects
                        .iter()
                        .any(|p| !p.vitest_setup.is_empty() || !p.module_name_mapper.is_empty())
                })
        }) {
            return;
        }
        use crate::codebase::dependencies::graph::LinkedVisible;
        use crate::codebase::ts_resolver::ScopedImportResolver;
        use std::sync::Arc;
        let visible = Arc::new(
            visible_paths
                .iter()
                .cloned()
                .collect::<crate::fx::PathSet>(),
        );
        let links = sources.plan_links.get().cloned();
        let scoped = match &links {
            Some(inputs) => ScopedImportResolver::from_prepared_lookup(
                catalog,
                Arc::new(LinkedVisible {
                    ordinary: visible.clone(),
                    inputs: inputs.clone(),
                }),
            ),
            None => ScopedImportResolver::from_visible(catalog, visible.as_ref()),
        }
        .with_sources(sources);
        let resolver = crate::codebase::ts_resolver::WorkspaceFallbackResolver::new(
            &scoped,
            workspace,
            visible.as_ref(),
        );
        for runner in runners {
            let Some(Ok(projects)) = self.projects.get_mut(&runner) else {
                continue;
            };
            for (index, project) in projects.iter_mut().enumerate() {
                let fallback_root = project
                    .scope
                    .as_deref()
                    .map(|scope| crate::config::resolve(root, std::path::Path::new(scope)))
                    .unwrap_or_else(|| root.to_path_buf());
                // Keep the original package names for setup resolution.
                let mapper_resolver = (!project.module_name_mapper.is_empty())
                    .then(|| {
                        crate::integration_tests::test_config::jest::mapper::ModuleNameMapperResolver::new(
                            &resolver,
                            &project.module_name_mapper,
                        )
                        .ok()
                    })
                    .flatten();
                if let Some(mapped) = &mapper_resolver {
                    self.bound_mappers.insert(
                        (runner, index),
                        mapped.bind_for_graph(&fallback_root.join("jest.config.js")),
                    );
                }
                let active_resolver: &dyn crate::codebase::ts_resolver::ImportResolution =
                    match mapper_resolver.as_ref() {
                        Some(mapped) => mapped,
                        None => &resolver,
                    };
                for setup in &mut project.vitest_setup {
                    // Explicit policies intentionally clear the project scope.
                    // Parsed setup declarations retain their original effective
                    // root, which is the only sound base for a re-resolution.
                    let resolution_base = if setup.resolution_base.as_os_str().is_empty() {
                        fallback_root.clone()
                    } else {
                        setup.resolution_base.clone()
                    };
                    crate::integration_tests::resolve_setup_dependencies(
                        std::iter::once(&mut *setup),
                        &resolution_base,
                        root,
                        active_resolver,
                    );
                    if let Some(links) = &links {
                        if let Some(path) = setup.resolved_path.as_mut() {
                            let mut targets = links.descendant_targets(path);
                            if let Some(last) = targets.pop() {
                                setup.trigger_paths.extend(targets.iter().cloned());
                                setup.trigger_paths.insert(last.clone());
                                if !targets.is_empty() {
                                    self.setup_link_aliases
                                        .entry(last.clone())
                                        .or_default()
                                        .extend(targets);
                                }
                                *path = last;
                            }
                        }
                        for paths in [
                            &mut setup.trigger_paths,
                            &mut setup.resolver_candidate_paths,
                            &mut setup.transitive_trigger_paths,
                        ] {
                            let mut projected = paths
                                .iter()
                                .flat_map(|path| links.descendant_targets(path))
                                .collect();
                            paths.append(&mut projected);
                        }
                    }
                }
            }
        }
    }
}
