/// Config-derived graph settings prepared once for an aggregate check request.
#[doc(hidden)]
pub struct PreparedGraphConfig {
    options: Option<GraphConfigOptions>,
    plan_http: bool,
    plan_routes: bool,
    playwright_failed: bool,
    unresolved_projects: crate::codebase::playwright_hooks::UnresolvedProjects,
    playwright_preparation_failures: Vec<PlaywrightPreparationFailure>,
    playwright_settings: Vec<crate::codebase::playwright_facts::Settings>,
    planned_specs: Vec<(PathBuf, String)>,
    no_page_specs: bool,
    navigation_closure: bool,
    integration_routes_only: bool,
    workspace: std::sync::Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    workflow_documents: Option<std::sync::Arc<crate::codebase::ci_workflows::ParsedWorkflowSet>>,
    workflow_inputs:
        Option<std::sync::Arc<crate::codebase::ci_workflows::PreparedWorkflowTopologyInputs>>,
}

impl PreparedGraphConfig {
    #[doc(hidden)]
    pub fn dotnet_projects(&self) -> &[crate::codebase::dotnet::DotnetConfigProject] {
        self.options.as_ref().map_or(&[], |options| &options.dotnet_projects)
    }

    #[doc(hidden)]
    pub fn disable_playwright(&mut self) {
        self.playwright_failed = true;
    }

    /// Build the Playwright fact scope required by prepared graph edge
    /// producers, merging one fact plan per resolved frontend app so a
    /// multi-app repository's route/selector facts all get collected
    /// instead of only the arbitrarily-first app's.
    #[doc(hidden)]
    pub fn playwright_fact_plan(
        &self,
        root: &Path,
        tsconfig: &crate::codebase::ts_resolver::TsConfig,
        visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
    ) -> anyhow::Result<Option<crate::codebase::check_facts::PlaywrightFactPlan>> {
        self.scoped_playwright_fact_plan(root, tsconfig, visible_paths, None)
    }

    #[doc(hidden)]
    pub fn scoped_playwright_fact_plan(
        &self,
        root: &Path,
        tsconfig: &crate::codebase::ts_resolver::TsConfig,
        visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
        catalog: Option<&std::sync::Arc<crate::codebase::ts_resolver::TsConfigCatalog>>,
    ) -> anyhow::Result<Option<crate::codebase::check_facts::PlaywrightFactPlan>> {
        let mut merged = (crate::codebase::playwright_hooks::hooks().graph_fact_plan)(
            root,
            self.playwright_scope(),
            visible_paths,
            tsconfig,
            catalog.map(std::sync::Arc::as_ref),
        )?;
        if let Some(plan) = merged.as_mut() {
            plan.navigation_closure = self.navigation_closure;
            let workspace = std::sync::Arc::clone(&self.workspace);
            if let Some(catalog) = catalog {
                plan.configure_module_resolution_with_catalog(
                    std::sync::Arc::clone(catalog), workspace, visible_paths, root,
                );
            } else {
                plan.configure_module_resolution(
                    std::sync::Arc::new(tsconfig.clone()), workspace, visible_paths, root,
                );
            }
        }
        Ok(merged)
    }

    #[doc(hidden)]
    pub fn workspace(&self) -> &crate::codebase::workspace_resolution::IndexedWorkspaceMap {
        self.workspace.as_ref()
    }

    /// Backend route globs active in the planned graph. Test planning seeds
    /// those route-handler files so HTTP and route edge construction can
    /// extract their routes.
    #[doc(hidden)]
    pub fn backend_route_seed_globset(&self) -> Option<GlobSet> {
        compile_backend_route_seed_globset(self.options.as_ref()?, self.plan_http, self.plan_routes)
    }

    pub fn workflow_documents(
        &self,
    ) -> Option<crate::codebase::ci_workflows::PreparedWorkflowDocuments<'_>> {
        use crate::codebase::ci_workflows::PreparedWorkflowDocuments;
        self.workflow_inputs
            .as_deref()
            .map(PreparedWorkflowDocuments::Topology)
            .or_else(|| {
                self.workflow_documents
                    .as_deref()
                    .map(PreparedWorkflowDocuments::Documents)
            })
    }

    #[doc(hidden)]
    pub fn set_workflow_inputs(
        &mut self,
        inputs: Option<
            std::sync::Arc<crate::codebase::ci_workflows::PreparedWorkflowTopologyInputs>,
        >,
    ) {
        self.workflow_documents = None;
        self.workflow_inputs = inputs;
    }

    /// Supply request-prepared workflow documents for graph projections.
    #[doc(hidden)]
    pub fn set_workflow_documents(
        &mut self,
        documents: Option<std::sync::Arc<crate::codebase::ci_workflows::ParsedWorkflowSet>>,
    ) {
        self.workflow_inputs = None;
        self.workflow_documents = documents;
    }
}

include!("files_config_prepared/constructors.rs");
include!("files_config_prepared/test_plan_queues.rs");

fn prepare_graph_config_inner(
    root: &Path,
    plan: GraphBuildPlan,
    codebase_config: &crate::codebase::config::Config,
    config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
    preparation: PreparedGraphOptions,
) -> anyhow::Result<PreparedGraphConfig> {
    let PreparedGraphOptions {
        test_filter,
        workspace,
        partial,
    } = preparation;
    let options = graph_plan_needs_config(plan).then(|| {
        graph_config_options_from_loaded_with_test_filter(
            root,
            codebase_config,
            config,
            &visible_paths.paths_for(root),
            test_filter,
        )
    });
    let playwright = crate::codebase::playwright_hooks::hooks();
    let (playwright_settings, playwright_preparation_failures) =
        (playwright.graph_settings)(root, plan, config, visible_paths, partial)?;
    let no_page_specs = plan.playwright_routes
        && !(playwright.may_open_pages)(root, &playwright_settings, visible_paths);
    Ok(PreparedGraphConfig {
        options,
        plan_http: plan.http,
        plan_routes: plan.routes,
        playwright_failed: playwright_settings.is_empty()
            && !playwright_preparation_failures.is_empty(),
        unresolved_projects: Default::default(),
        playwright_preparation_failures,
        playwright_settings,
        planned_specs: Vec::new(),
        no_page_specs,
        navigation_closure: plan.playwright_routes && !no_page_specs,
        integration_routes_only: plan.playwright_integration_routes
            && !plan.playwright_routes
            && !plan.playwright_selectors,
        workspace: workspace.unwrap_or_else(|| {
            std::sync::Arc::new(
                crate::codebase::package_analysis::load_indexed_from_source_store(
                    root,
                    &visible_paths.source_store_for(root),
                )
                .unwrap_or_default(),
            )
        }),
        workflow_documents: None,
        workflow_inputs: None,
    })
}

#[doc(hidden)]
pub fn ts_fact_plan_and_context_for_plan_with_prepared(
    root: &Path,
    plan: GraphBuildPlan,
    prepared: &PreparedGraphConfig,
) -> (TsFactPlan, TsFactContext) {
    (
        effective_ts_fact_plan(plan, prepared.options.as_ref()),
        ts_fact_context_from_options(root, plan, prepared.options.as_ref()),
    )
}

include!("files_config_prepared/cross_language.rs");
include!("files_config_prepared/partial.rs");

include!("files_config_prepared/failure.rs");
