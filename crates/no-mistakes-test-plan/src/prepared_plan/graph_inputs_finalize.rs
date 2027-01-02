use super::{
    Arc, GraphBuildPlan, HashSet, NoMistakesConfig, Path, PathBuf, PlanArgs, PreparedGraphConfig,
    Result, SourceStore, TsConfig, VisiblePathSnapshot,
};

pub(super) struct PreliminaryGraphInputs {
    pub(super) tsconfig_candidate_roots: Vec<PathBuf>,
    pub(super) preliminary_tsconfig_roots: Vec<PathBuf>,
    pub(super) preliminary_tsconfig_catalog:
        Arc<no_mistakes_core::codebase::ts_resolver::TsConfigCatalog>,
    pub(super) framework_plan: no_mistakes_core::codebase::test_discovery::FrameworkPreparationPlan,
    pub(super) discovery_files: Vec<PathBuf>,
    pub(super) skipped_files: usize,
    pub(super) excluded_configs: HashSet<PathBuf>,
    pub(super) resource_candidates: Vec<PathBuf>,
    pub(super) runner_graph_indexable: Vec<PathBuf>,
    pub(super) graph_plan: GraphBuildPlan,
    pub(super) codebase_config: no_mistakes_core::codebase::config::Config,
    pub(super) runner_graph_plan: no_mistakes_core::codebase::ts_source::facts::TsFactPlan,
    pub(super) runner_graph_context: no_mistakes_core::codebase::ts_source::facts::TsFactContext,
    pub(super) playwright_fact_plan:
        Option<no_mistakes_core::codebase::check_facts::PlaywrightFactPlan>,
    pub(super) automatic_queue_evidence: bool,
}

pub(super) fn prepare_test_projects(
    root: &Path,
    config: &NoMistakesConfig,
    root_visible_paths: &[PathBuf],
    sources: &Arc<SourceStore>,
    prelim: &PreliminaryGraphInputs,
) -> no_mistakes_core::codebase::test_discovery::PreparedTestProjects {
    no_mistakes_core::perf_trace::trace("tests_plan.test_projects", || {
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
                playwright: prelim.playwright_fact_plan.clone(),
                preparation_plan: &prelim.framework_plan,
            },
        )
    })
}

pub(super) struct FinalizeGraphInputs<'a> {
    pub(super) runner_context: no_mistakes_core::codebase::ts_source::facts::TsFactContext,
    pub(super) collected: &'a crate::changed_files::ChangedFiles,
    pub(super) root: &'a Path,
    pub(super) args: &'a PlanArgs,
    pub(super) tsconfig: &'a TsConfig,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) visible_paths: &'a Arc<VisiblePathSnapshot>,
    pub(super) root_visible_paths: &'a [PathBuf],
    pub(super) sources: &'a Arc<SourceStore>,
    pub(super) preliminary_tsconfig_roots: &'a [PathBuf],
    pub(super) preliminary_tsconfig_catalog:
        Arc<no_mistakes_core::codebase::ts_resolver::TsConfigCatalog>,
    pub(super) tsconfig_candidate_roots: Vec<PathBuf>,
    pub(super) prepared_test_projects:
        no_mistakes_core::codebase::test_discovery::PreparedTestProjects,
    pub(super) graph_plan: GraphBuildPlan,
    pub(super) codebase_config: &'a no_mistakes_core::codebase::config::Config,
    pub(super) automatic_queue_evidence: bool,
}

pub(super) fn finalize_resolver_and_config(
    input: FinalizeGraphInputs<'_>,
) -> Result<(
    Arc<no_mistakes_core::codebase::ts_resolver::TsConfigCatalog>,
    Arc<no_mistakes_core::codebase::test_discovery::PreparedTestProjects>,
    no_mistakes_core::codebase::test_filter::TestFileFilter,
    PreparedGraphConfig,
)> {
    let FinalizeGraphInputs {
        root,
        args,
        tsconfig,
        config,
        visible_paths,
        root_visible_paths,
        sources,
        preliminary_tsconfig_roots,
        preliminary_tsconfig_catalog,
        mut tsconfig_candidate_roots,
        runner_context,
        collected,
        mut prepared_test_projects,
        graph_plan,
        codebase_config,
        automatic_queue_evidence,
    } = input;
    tsconfig_candidate_roots.extend(prepared_test_projects.tsconfig_candidate_roots(root));
    let tsconfig_catalog =
        no_mistakes_core::codebase::test_discovery::reuse_or_rebuild_prepared_catalog(
            preliminary_tsconfig_catalog,
            preliminary_tsconfig_roots,
            &mut tsconfig_candidate_roots,
            |candidate_roots| {
                super::helpers::build_tsconfig_catalog(
                    root,
                    args.tsconfig.as_deref(),
                    tsconfig,
                    candidate_roots,
                    root_visible_paths,
                    sources,
                )
            },
        );
    prepared_test_projects.reparse_vitest_with_final_catalog(
        root,
        config,
        root_visible_paths,
        Arc::clone(&tsconfig_catalog),
        Arc::clone(sources),
    );
    prepared_test_projects.include_runtime_tests(sources, &runner_context)?;
    let test_filter =
        no_mistakes_core::codebase::test_filter::TestFileFilter::from_prepared_projects(
            root,
            config,
            root_visible_paths,
            prepared_test_projects.project_filters(),
        );
    let mut prepared_graph_config =
        no_mistakes_core::codebase::dependencies::graph::prepare_graph_config_with_test_filter(
            root,
            graph_plan,
            codebase_config,
            config,
            visible_paths,
            test_filter.clone(),
        )?
        .with_test_plan_queue_edges(automatic_queue_evidence);
    super::queue_diff_facts::apply(root, collected, sources, config, &mut prepared_graph_config);
    prepared_test_projects.reresolve_vitest_setups(
        root,
        &tsconfig_catalog,
        root_visible_paths,
        prepared_graph_config.workspace(),
        Arc::clone(sources),
    );
    let prepared_test_projects = Arc::new(prepared_test_projects);
    Ok((
        tsconfig_catalog,
        prepared_test_projects,
        test_filter,
        prepared_graph_config,
    ))
}
