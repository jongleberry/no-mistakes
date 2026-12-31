use super::helpers::{build_tsconfig_catalog, discover_plan_scope_files};
use super::{
    scope, test_runner, Arc, GraphInputs, JsonAssetChanges, PreparedTestPlanInputs, Result,
    SourceStore, TsConfig, WorkspaceMap,
};
use no_mistakes_core::codebase::test_discovery::FrameworkPreparationPlan;
impl PreparedTestPlanInputs {
    pub(super) fn prepare_graph(
        &mut self,
        tsconfig: &TsConfig,
        sources: &Arc<SourceStore>,
        workspace_map: &WorkspaceMap,
        json_assets: &JsonAssetChanges,
    ) -> Result<GraphInputs> {
        let inferred = self.workspace_vitest_config(workspace_map, sources);
        let Self {
            args,
            root,
            visible_paths,
            root_visible_paths,
            collected,
            ..
        } = &*self;
        let config = inferred.as_ref().unwrap_or(&self.config);
        let prelim = no_mistakes_core::perf_trace::trace(
            "tests_plan.resolver",
            || -> Result<_> {
                let mut tsconfig_candidate_roots =
                    Vec::with_capacity(workspace_map.packages.len() + 1);
                tsconfig_candidate_roots.push(root.clone());
                tsconfig_candidate_roots.extend(
                    workspace_map
                        .packages
                        .iter()
                        .map(|package| package.dir.clone()),
                );
                tsconfig_candidate_roots.extend(
                    no_mistakes_core::integration_tests::configured_runner_config_dirs_from_visible(
                        root,
                        config,
                        root_visible_paths,
                    ),
                );
                let preliminary_tsconfig_roots = tsconfig_candidate_roots.clone();
                let preliminary_tsconfig_catalog = build_tsconfig_catalog(
                    root,
                    args.tsconfig.as_deref(),
                    tsconfig,
                    &tsconfig_candidate_roots,
                    root_visible_paths,
                    sources,
                );
                let framework_plan = args
                    .framework
                    .map_or_else(FrameworkPreparationPlan::all, |framework| {
                        FrameworkPreparationPlan::for_runners([test_runner(framework)])
                    });
                let excluded_configs =
                    framework_plan.excluded_config_paths(root, config, root_visible_paths);
                let super::helpers::PlanScopeFiles {
                    mut discovery_files,
                    skipped_files,
                    resource_candidates,
                    runner_graph_indexable,
                } = discover_plan_scope_files(
                    root,
                    config,
                    visible_paths,
                    root_visible_paths,
                    collected,
                    &excluded_configs,
                    sources.plan_links.get().map(AsRef::as_ref),
                );
                let graph_plan = self.graph_plan;
                if graph_plan.rust_test_plan {
                    super::plan_inputs_guard::include_cargo_fixtures(
                        root,
                        config,
                        root_visible_paths,
                        &mut discovery_files,
                    );
                }
                use no_mistakes_core::codebase::config::config_from_loaded_v2;
                let codebase_config = config_from_loaded_v2(root, args.config.as_deref(), config);
                let preliminary_graph_config =
                no_mistakes_core::codebase::dependencies::graph::prepare_graph_config_with_test_filter(
                    root,
                    graph_plan,
                    &codebase_config,
                    config,
                    visible_paths,
                    no_mistakes_core::codebase::test_filter::TestFileFilter::fallback_only(),
                )?;
                let (runner_graph_plan, mut runner_graph_context) =
                no_mistakes_core::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
                    root,
                    graph_plan,
                    &preliminary_graph_config,
                );
                runner_graph_context.set_fixture_reads(
                    self.changes_input
                        .as_ref()
                        .and_then(super::super::plan::changes::ChangesInput::fixture_reads),
                );
                runner_graph_context.plan_links = sources.plan_links.get().cloned();
                runner_graph_context.json_key_uses = json_assets.uses.clone();
                let playwright_fact_plan =
                    if no_mistakes_core::playwright::integration_routes::configured(config) {
                        preliminary_graph_config.playwright_fact_plan(
                            root,
                            tsconfig,
                            visible_paths,
                        )?
                    } else {
                        None
                    };
                Ok(super::graph_inputs_finalize::PreliminaryGraphInputs {
                    tsconfig_candidate_roots,
                    preliminary_tsconfig_roots,
                    preliminary_tsconfig_catalog,
                    framework_plan,
                    discovery_files,
                    skipped_files,
                    excluded_configs,
                    resource_candidates,
                    runner_graph_indexable,
                    graph_plan,
                    codebase_config,
                    runner_graph_plan,
                    runner_graph_context,
                    playwright_fact_plan,
                })
            },
        )?;
        let mut projects = no_mistakes_core::perf_trace::trace("tests_plan.test_projects", || {
            no_mistakes_core::codebase::test_discovery::prepare_test_projects_from_visible_with_sources_and_plan(
                root,
                config,
                root_visible_paths,
                Arc::clone(&prelim.preliminary_tsconfig_catalog),
                no_mistakes_core::codebase::test_discovery::PreparedTestProjectRequest {
                    discovery_files: &prelim.discovery_files,
                    graph: (
                        &prelim.runner_graph_indexable,
                        prelim.runner_graph_plan,
                        prelim.runner_graph_context.clone(),
                    ),
                    sources: Arc::clone(sources),
                    collect_graph_facts: true,
                    playwright: prelim.playwright_fact_plan,
                    preparation_plan: &prelim.framework_plan,
                },
            )
        });
        let dotnet = args.framework == Some(no_mistakes_core::tests::TestFramework::Dotnet);
        projects.match_changed_dotnet_copies(&collected.files, config, sources, dotnet);
        projects.launch_changed_jest_lists(&collected.files);
        let (tsconfig_catalog, prepared_test_projects, test_filter, prepared_graph_config) =
            no_mistakes_core::perf_trace::trace("tests_plan.resolver", || {
                super::graph_inputs_finalize::finalize_resolver_and_config(
                    super::graph_inputs_finalize::FinalizeGraphInputs {
                        root,
                        args,
                        tsconfig,
                        config,
                        visible_paths,
                        root_visible_paths,
                        sources,
                        preliminary_tsconfig_roots: &prelim.preliminary_tsconfig_roots,
                        preliminary_tsconfig_catalog: prelim.preliminary_tsconfig_catalog,
                        tsconfig_candidate_roots: prelim.tsconfig_candidate_roots,
                        runner_context: prelim.runner_graph_context,
                        prepared_test_projects: projects,
                        graph_plan: prelim.graph_plan,
                        codebase_config: &prelim.codebase_config,
                    },
                )
            })?;
        let seed_inventory = no_mistakes_core::perf_trace::trace("tests_plan.resolver", || {
            scope::build_seed_inventory(scope::SeedScopeRequest {
                root,
                args,
                config,
                config_path: self.config_path.as_deref(),
                tsconfig,
                visible_paths,
                root_visible_paths,
                sources,
                discovery_files: &prelim.discovery_files,
                skipped_files: prelim.skipped_files,
                prepared_graph_config: &prepared_graph_config,
                prepared_test_projects: &prepared_test_projects,
                collected,
            })
        })?;
        Ok(GraphInputs {
            tsconfig_catalog,
            discovery_files: prelim.discovery_files,
            excluded_configs: prelim.excluded_configs,
            resource_candidates: prelim.resource_candidates,
            seed_inventory,
            graph_plan: prelim.graph_plan,
            prepared_graph_config,
            prepared_test_projects,
            test_filter,
        })
    }
}
