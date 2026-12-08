use super::helpers::framework_graph_plan;
use super::*;

impl PreparedTestPlanInputs {
    pub(super) fn prepare_graph(
        &self,
        tsconfig: &TsConfig,
        sources: &Arc<SourceStore>,
        workspace_map: &WorkspaceMap,
    ) -> Result<GraphInputs> {
        let Self {
            args,
            root,
            config,
            visible_paths,
            root_visible_paths,
            collected,
            ..
        } = self;
        let prelim = crate::perf_trace::trace("tests_plan.resolver", || -> Result<_> {
            let mut tsconfig_candidate_roots = Vec::with_capacity(workspace_map.packages.len() + 1);
            tsconfig_candidate_roots.push(root.clone());
            tsconfig_candidate_roots.extend(
                workspace_map
                    .packages
                    .iter()
                    .map(|package| package.dir.clone()),
            );
            tsconfig_candidate_roots.extend(
                no_mistakes::integration_tests::configured_runner_config_dirs_from_visible(
                    root,
                    config,
                    root_visible_paths,
                ),
            );
            let preliminary_tsconfig_roots = tsconfig_candidate_roots.clone();
            let preliminary_tsconfig_catalog =
                Arc::new(if let Some(path) = args.tsconfig.as_deref() {
                    let path = crate::config::resolve(root, path);
                    no_mistakes::codebase::ts_resolver::TsConfigCatalog::forced(
                        root,
                        tsconfig.clone(),
                        Some(no_mistakes::codebase::ts_resolver::normalize_path(&path)),
                    )
                } else {
                    no_mistakes::codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources(
                        root,
                        &tsconfig_candidate_roots,
                        root_visible_paths,
                        sources,
                    )
                });
            let framework_plan = args.framework.map_or_else(
                no_mistakes::codebase::test_discovery::FrameworkPreparationPlan::all,
                |framework| {
                    no_mistakes::codebase::test_discovery::FrameworkPreparationPlan::for_runners([
                        test_runner(framework),
                    ])
                },
            );
            let excluded_configs =
                framework_plan.excluded_config_paths(root, config, root_visible_paths);
            let graph_all_files = no_mistakes::codebase::ts_source::discover_files_from_visible(
                root,
                &[],
                root_visible_paths,
            );
            let discovery_files =
                no_mistakes::codebase::ts_source::filter_discovered_files_by_skip_directories(
                    root,
                    &config.filesystem.skip_directories,
                    &graph_all_files,
                );
            let mut resource_candidates = visible_paths.tracked_paths_for(root).as_ref().clone();
            // Include deleted resources so reverse impact can follow their phantom nodes.
            resource_candidates.extend(collected.deleted.iter().cloned());
            let mut graph_files =
                GraphFiles::from_files_with_resource_candidates_excluding_indexable(
                    graph_all_files.clone(),
                    // Preserve tracked runtime inputs under source-skipped directories
                    // such as `fixtures/`; they are resource targets, not parse roots.
                    resource_candidates,
                    &excluded_configs,
                );
            for path in &collected.authoritative_files {
                graph_files.add_explicit_root(path);
            }
            // Only generic plans opt into symbol edges.
            let mut graph_plan = args
                .framework
                .map_or_else(GraphBuildPlan::all, framework_graph_plan)
                .with_symbols(args.framework.is_none() && args.include_symbols);
            if no_mistakes::playwright::integration_routes::configured(config)
                && matches!(args.framework, None | Some(TestFramework::Vitest))
            {
                graph_plan.playwright_routes = true;
            }
            let codebase_config = no_mistakes::codebase::config::config_from_loaded_v2(
                root,
                args.config.as_deref(),
                config,
            );
            let preliminary_graph_config =
                no_mistakes::codebase::dependencies::graph::prepare_graph_config_with_test_filter(
                    root,
                    graph_plan,
                    &codebase_config,
                    config,
                    visible_paths,
                    no_mistakes::codebase::test_filter::TestFileFilter::fallback_only(),
                )?;
            let (runner_graph_plan, mut runner_graph_context) =
                no_mistakes::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
                    root,
                    graph_plan,
                    &preliminary_graph_config,
                );
            runner_graph_context.set_fixture_reads(
                self.changes_input
                    .as_ref()
                    .and_then(super::super::plan::changes::ChangesInput::fixture_reads),
            );
            let playwright_fact_plan =
                if no_mistakes::playwright::integration_routes::configured(config) {
                    preliminary_graph_config.playwright_fact_plan(root, tsconfig, visible_paths)?
                } else {
                    None
                };
            Ok(super::graph_inputs_finalize::PreliminaryGraphInputs {
                tsconfig_candidate_roots,
                preliminary_tsconfig_roots,
                preliminary_tsconfig_catalog,
                framework_plan,
                discovery_files,
                graph_files,
                graph_plan,
                codebase_config,
                runner_graph_plan,
                runner_graph_context,
                playwright_fact_plan,
            })
        })?;
        let prepared_test_projects = crate::perf_trace::trace("tests_plan.test_projects", || {
            no_mistakes::codebase::test_discovery::prepare_test_projects_from_visible_with_sources_and_plan(
                root,
                config,
                root_visible_paths,
                Arc::clone(&prelim.preliminary_tsconfig_catalog),
                no_mistakes::codebase::test_discovery::PreparedTestProjectRequest {
                    discovery_files: &prelim.discovery_files,
                    graph: (
                        prelim.graph_files.indexable(),
                        prelim.runner_graph_plan,
                        prelim.runner_graph_context,
                    ),
                    sources: Arc::clone(sources),
                    collect_graph_facts: true,
                    playwright: prelim.playwright_fact_plan,
                    preparation_plan: &prelim.framework_plan,
                },
            )
        });
        let (tsconfig_catalog, prepared_test_projects, test_filter, prepared_graph_config) =
            crate::perf_trace::trace("tests_plan.resolver", || {
                super::graph_inputs_finalize::finalize_resolver_and_config(
                    super::graph_inputs_finalize::FinalizeGraphInputs {
                        root,
                        config,
                        visible_paths,
                        root_visible_paths,
                        sources,
                        preliminary_tsconfig_roots: &prelim.preliminary_tsconfig_roots,
                        preliminary_tsconfig_catalog: prelim.preliminary_tsconfig_catalog,
                        tsconfig_candidate_roots: prelim.tsconfig_candidate_roots,
                        prepared_test_projects,
                        graph_plan: prelim.graph_plan,
                        codebase_config: &prelim.codebase_config,
                    },
                )
            })?;

        Ok(GraphInputs {
            tsconfig_catalog,
            graph_files: prelim.graph_files,
            graph_plan: prelim.graph_plan,
            prepared_graph_config,
            prepared_test_projects,
            test_filter,
        })
    }
}
