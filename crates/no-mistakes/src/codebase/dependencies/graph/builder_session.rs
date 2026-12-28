impl DepGraph {
    pub(crate) fn build_with_plan_files_config_facts_and_session(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        graph_files: &GraphFiles,
        config_path: Option<&Path>,
        facts: Option<&dyn TsFactLookup>,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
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
                tsconfig_catalog: None,
                plan,
                graph_files,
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
            facts,
            SuppliedFactPolicy::FillSparse,
            session,
        )
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "Graph test helper entrypoint."))]
    pub(crate) fn build_with_plan_files_prepared_config_and_facts(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        graph_files: &GraphFiles,
        config_path: Option<&Path>,
        prepared: &PreparedGraphConfig,
        facts: Option<&dyn TsFactLookup>,
    ) -> Result<Self> {
        Self::build_with_plan_files_prepared_config_facts_and_session(
            PreparedGraphBuildRequest {
                root,
                tsconfig,
                plan,
                graph_files,
                config_path,
                prepared,
                facts,
            },
            crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current()),
        )
    }
}
