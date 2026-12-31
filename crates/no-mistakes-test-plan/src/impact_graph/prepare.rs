use super::{
    build, catalog, configured_runner_config_dirs_from_visible, Arc, FrameworkPreparationPlan,
    GraphBuildPlan, GraphFiles, PreparedImpactGraph, PreparedImpactGraphRequest,
    PreparedTestProjectRequest, Result, TestRunner, TsConfig, TsConfigCatalog,
};
use no_mistakes_core::codebase::test_discovery::PreparedTestProjects;

pub(super) struct Inputs {
    pub(super) projects: PreparedTestProjects,
    pub(super) graph_plan: GraphBuildPlan,
    pub(super) graph_files: GraphFiles,
    pub(super) codebase_config: no_mistakes_core::codebase::config::Config,
    pub(super) catalog: Arc<TsConfigCatalog>,
    pub(super) tsconfig: TsConfig,
}

pub(super) fn build_test_impact_graph_for_request(
    request: PreparedImpactGraphRequest<'_>,
) -> Result<PreparedImpactGraph> {
    let PreparedImpactGraphRequest {
        root,
        tsconfig_path,
        config,
        config_path,
        visible,
        sources,
        session: _,
        include_symbols,
        additional_indexable: _,
        additional_fact_plan,
    } = request;
    let visible_paths = visible.paths_for(root);
    let sources = Arc::clone(sources);
    let tsconfig =
        no_mistakes_core::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
            tsconfig_path,
            root,
            &visible_paths,
            &sources,
        )
        .or_else(|error| {
            if tsconfig_path.is_some() {
                Err(error)
            } else {
                Ok(TsConfig {
                    dir: root.to_path_buf(),
                    paths: Vec::new(),
                    paths_dir: root.to_path_buf(),
                    base_url: None,
                })
            }
        })?;
    let mut catalog_roots = vec![root.to_path_buf()];
    catalog_roots.extend(configured_runner_config_dirs_from_visible(
        root,
        config,
        &visible_paths,
    ));
    let preliminary_roots = catalog_roots.clone();
    let preliminary_catalog = catalog(
        root,
        &tsconfig,
        tsconfig_path,
        &catalog_roots,
        &visible_paths,
        &sources,
    );
    // TestOf classification is the union of every configured suite. Prepare
    // all runners in this same pass so native project filters remain
    // authoritative while Vitest setup dependencies are attached below.
    let framework_plan = FrameworkPreparationPlan::all();
    let excluded_configs = framework_plan.excluded_config_paths(root, config, &visible_paths);
    let mut graph_files = GraphFiles::from_files_with_resource_candidates_excluding_indexable(
        no_mistakes_core::codebase::ts_source::discover_files_from_visible(
            root,
            &config.filesystem.skip_directories,
            &visible_paths,
        ),
        visible.paths_for(root).as_ref().clone(),
        &excluded_configs,
    );
    graph_files.set_deferred_skipped_candidates(
        root,
        Arc::clone(&visible_paths),
        config.filesystem.skip_directories.clone(),
        config.filesystem.follow_build_output,
    );

    // Only the impact projection needs Cargo's test modules and fixture links.
    let manifest = no_mistakes_invocation::RepoPath::resolve_os_path(root, "Cargo.toml");
    let cargo = !config.tests.rust.packages.is_empty() || visible_paths.contains(&manifest);
    let graph_plan = GraphBuildPlan {
        rust_test_facts: cargo,
        rust_impact: cargo,
        ..GraphBuildPlan::test_impact().with_symbols(include_symbols)
    };
    let codebase_config =
        no_mistakes_core::codebase::config::config_from_loaded_v2(root, config_path, config);
    let preliminary_graph_config =
        no_mistakes_core::codebase::dependencies::graph::prepare_graph_config_with_test_filter(
            root,
            graph_plan,
            &codebase_config,
            config,
            visible,
            no_mistakes_core::codebase::test_filter::TestFileFilter::fallback_only(),
        )?
        .with_all_queue_edges();
    let (mut runner_fact_plan, runner_fact_context) =
        no_mistakes_core::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
            root,
            graph_plan,
            &preliminary_graph_config,
        );
    runner_fact_plan.include(additional_fact_plan);
    let discovery_files =
        no_mistakes_core::codebase::ts_source::filter_discovered_files_by_skip_directories(
            root,
            &config.filesystem.skip_directories,
            graph_files.all(),
        );
    let mut projects =
        no_mistakes_core::codebase::test_discovery::prepare_test_projects_from_visible_with_sources_and_plan(
            root,
            config,
            &visible_paths,
            Arc::clone(&preliminary_catalog),
            PreparedTestProjectRequest {
                discovery_files: &discovery_files,
                graph: (graph_files.indexable(), runner_fact_plan, runner_fact_context),
                sources: Arc::clone(&sources),
                collect_graph_facts: true,
                playwright: if no_mistakes_core::playwright::integration_routes::configured(config) {
                    preliminary_graph_config.playwright_fact_plan(root, &tsconfig, visible)?
                } else { None },
                preparation_plan: &framework_plan,
            },
        );
    catalog_roots.extend(projects.tsconfig_candidate_roots(root));
    let catalog = no_mistakes_core::codebase::test_discovery::reuse_or_rebuild_prepared_catalog(
        preliminary_catalog,
        &preliminary_roots,
        &mut catalog_roots,
        |catalog_roots| {
            catalog(
                root,
                &tsconfig,
                tsconfig_path,
                catalog_roots,
                &visible_paths,
                &sources,
            )
        },
    );
    projects.reparse_vitest_with_final_catalog(
        root,
        config,
        &visible_paths,
        Arc::clone(&catalog),
        Arc::clone(&sources),
    );
    projects.reresolve_vitest_setups(
        root,
        &catalog,
        &visible_paths,
        preliminary_graph_config.workspace(),
        Arc::clone(&sources),
    );
    build::finish(
        request,
        Inputs {
            projects,
            graph_plan,
            graph_files,
            codebase_config,
            catalog,
            tsconfig,
        },
    )
}

pub(super) fn runner_projects(
    projects: &PreparedTestProjects,
    runner: TestRunner,
) -> Vec<no_mistakes_core::integration_tests::types::ConfigProject> {
    projects
        .prepared_projects(runner)
        .unwrap_or_default()
        .to_vec()
}
