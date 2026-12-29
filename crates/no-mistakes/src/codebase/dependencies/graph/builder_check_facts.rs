pub(crate) struct PreparedGraphBuildRequest<'a> {
    pub(crate) root: &'a Path,
    pub(crate) tsconfig: &'a TsConfig,
    pub(crate) plan: GraphBuildPlan,
    pub(crate) graph_files: &'a GraphFiles,
    pub(crate) config_path: Option<&'a Path>,
    pub(crate) prepared: &'a PreparedGraphConfig,
    pub(crate) facts: Option<&'a dyn TsFactLookup>,
}

pub(crate) struct PreparedCheckFactGraphBuildRequest<'a> {
    pub(crate) root: &'a Path,
    pub(crate) tsconfig: &'a TsConfig,
    pub(crate) tsconfig_catalog: &'a crate::codebase::ts_resolver::TsConfigCatalog,
    pub(crate) plan: GraphBuildPlan,
    pub(crate) files: Vec<PathBuf>,
    pub(crate) config_path: Option<&'a Path>,
    pub(crate) facts: &'a crate::codebase::check_facts::CheckFactMap,
    pub(crate) playwright: Option<&'a crate::playwright::rules::PreparedPlaywrightRules>,
    pub(crate) prepared: &'a PreparedGraphConfig,
}

#[doc(hidden)]
pub struct CompleteCheckFactGraphBuildRequest<'a> {
    pub root: &'a Path,
    pub tsconfig: &'a TsConfig,
    pub tsconfig_catalog: &'a crate::codebase::ts_resolver::TsConfigCatalog,
    pub plan: GraphBuildPlan,
    pub files: Vec<PathBuf>,
    pub config_path: Option<&'a Path>,
    pub facts: &'a crate::codebase::check_facts::CheckFactMap,
}

impl DepGraph {
    pub(crate) fn build_with_plan_files_prepared_config_facts_and_session(
        request: PreparedGraphBuildRequest<'_>,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        let PreparedGraphBuildRequest {
            root,
            tsconfig,
            plan,
            graph_files,
            config_path,
            prepared,
            facts,
        } = request;
        Self::build_with_plan_files_prepared_config_facts_resolution_cache_and_session(
            PreparedGraphBuild {
                root,
                tsconfig,
                tsconfig_catalog: None,
                plan,
                graph_files,
                config_path,
                prepared,
                facts,
                import_resolution_cache: None,
                dotnet_facts: None,
                swift_facts: None,
                swift_reverse_seeds: None,
                visible_paths: None,
            },
            session,
        )
    }

    pub(crate) fn build_with_plan_files_prepared_config_and_all_facts(
        input: PreparedGraphBuild<'_>,
    ) -> Result<Self> {
        Self::build_with_plan_files_prepared_config_facts_and_resolution_cache(input)
    }

    pub(crate) fn build_with_plan_files_prepared_config_all_facts_and_fixture_seeds(
        input: PreparedGraphBuild<'_>,
        rust_fixture_seeds: Option<&rust_test_facts::RustFixtureSeeds>,
    ) -> Result<Self> {
        let session =
            crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
        let PreparedGraphBuild {
            root,
            tsconfig,
            tsconfig_catalog,
            plan,
            graph_files,
            config_path,
            prepared,
            facts,
            import_resolution_cache,
            dotnet_facts,
            swift_facts,
            swift_reverse_seeds,
            visible_paths,
        } = input;
        Self::build_with_plan_files_options_facts_and_rust_fixture_seeds(
            GraphEdgeBuildInputs {
                route_projection: Default::default(),
                root,
                tsconfig,
                tsconfig_catalog,
                plan: prepared.effective_plan(plan),
                graph_files,
                workspace: Some(prepared.workspace()),
                config_options: prepared.options.as_ref(),
                playwright_settings: prepared.playwright_scope(),
                config_path,
                dotnet_facts,
                swift_facts,
                swift_reverse_seeds,
                import_resolution_cache,
                visible_paths,
                workflow_documents: prepared.workflow_documents(),
                interner: session.interner_arc(),
            },
            facts,
            SuppliedFactPolicy::RequireComplete,
            session,
            rust_fixture_seeds,
        )
    }

    pub(crate) fn build_with_prepared_check_facts_and_session(
        request: PreparedCheckFactGraphBuildRequest<'_>,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        let PreparedCheckFactGraphBuildRequest {
            root,
            tsconfig,
            tsconfig_catalog,
            plan,
            files,
            config_path,
            facts,
            playwright,
            prepared,
        } = request;
        let owned;
        let (graph_files, policy) = if let Some(projection) = &facts.export_projection {
            projection.validate(prepared, plan, &files, tsconfig_catalog)?;
            (&projection.files, SuppliedFactPolicy::ScopedExports)
        } else {
            owned = GraphFiles::from_files(files);
            (&owned, SuppliedFactPolicy::RequireComplete)
        };
        let workspace = prepared.workspace();
        let import_resolution_cache = playwright
            .and_then(|playwright| playwright.module_resolution())
            .and_then(|resolver| {
                resolver.graph_classifications(tsconfig_catalog, workspace, graph_files)
            });
        Self::build_with_plan_files_options_and_facts(
            GraphEdgeBuildInputs {
                route_projection: Default::default(),
                root,
                tsconfig,
                tsconfig_catalog: Some(tsconfig_catalog),
                plan: prepared.effective_plan(plan),
                graph_files,
                workspace: Some(workspace),
                config_options: prepared.options.as_ref(),
                playwright_settings: prepared.playwright_scope(),
                config_path,
                dotnet_facts: None,
                swift_facts: None,
                swift_reverse_seeds: None,
                import_resolution_cache,
                visible_paths: None,
                workflow_documents: prepared.workflow_documents(),
                interner: session.interner_arc(),
            },
            Some(facts as &dyn TsFactLookup),
            policy,
            session,
        )
    }

    #[doc(hidden)]
    pub fn build_with_complete_check_facts_and_session(
        request: CompleteCheckFactGraphBuildRequest<'_>,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        let CompleteCheckFactGraphBuildRequest {
            root,
            tsconfig,
            tsconfig_catalog,
            plan,
            files,
            config_path,
            facts,
        } = request;
        let graph_files = GraphFiles::from_files(files);
        let config_options = graph_config_options_for_plan_with_config_and_session(
            root,
            plan,
            config_path,
            Some(&session),
            Some(graph_files.all()),
        );
        Self::build_with_plan_files_options_and_facts(
            GraphEdgeBuildInputs {
                route_projection: Default::default(),
                root,
                tsconfig,
                tsconfig_catalog: Some(tsconfig_catalog),
                plan,
                graph_files: &graph_files,
                workspace: None,
                config_options: config_options.as_ref(),
                playwright_settings: Default::default(),
                config_path,
                dotnet_facts: None,
                swift_facts: None,
                swift_reverse_seeds: None,
                import_resolution_cache: None,
                visible_paths: None,
                workflow_documents: None,
                interner: session.interner_arc(),
            },
            Some(facts as &dyn TsFactLookup),
            SuppliedFactPolicy::RequireComplete,
            session,
        )
    }
}
