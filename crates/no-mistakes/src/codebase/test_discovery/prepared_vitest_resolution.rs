impl PreparedTestProjects {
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
        let visible: crate::fx::PathSet = visible_paths.iter().cloned().collect();
        let scoped =
            crate::codebase::ts_resolver::ScopedImportResolver::from_visible(catalog, &visible)
                .with_sources(
                    sources
                        as std::sync::Arc<dyn no_mistakes_ts_analysis::source_access::SourceAccess>,
                );
        let resolver = crate::codebase::ts_resolver::WorkspaceFallbackResolver::new(
            &scoped, workspace, &visible,
        );
        for runner in runners {
            let Some(Ok(projects)) = self.projects.get_mut(&runner) else {
                continue;
            };
            for project in projects {
                let fallback_root = project
                    .scope
                    .as_deref()
                    .map(|scope| crate::config::resolve(root, std::path::Path::new(scope)))
                    .unwrap_or_else(|| root.to_path_buf());
                // Bind package targets while the project catalog and workspace are available.
                // Capture templates still need the actual import before expansion.
                use crate::codebase::ts_resolver::ImportResolution;
                let importer = fallback_root.join("jest.config.js");
                for mapping in &mut project.module_name_mapper {
                    for target in &mut mapping.replacements {
                        if target.contains('$') || std::path::Path::new(target).is_absolute() {
                            continue;
                        }
                        if let Some(path) = resolver.resolve(target, &importer) {
                            *target =
                                crate::integration_tests::test_config::jest::mapper::slash_path(
                                    &path,
                                );
                        }
                    }
                }
                let mapper_resolver = (!project.module_name_mapper.is_empty())
                    .then(|| {
                        crate::integration_tests::test_config::jest::mapper::ModuleNameMapperResolver::new(
                            &resolver,
                            &project.module_name_mapper,
                        )
                        .ok()
                    })
                    .flatten();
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
                        std::iter::once(setup),
                        &resolution_base,
                        root,
                        active_resolver,
                    );
                }
            }
        }
    }
}
