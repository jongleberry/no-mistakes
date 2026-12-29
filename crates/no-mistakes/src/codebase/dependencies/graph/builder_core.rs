impl DepGraph {
    fn build_with_plan_files_options_and_facts(
        edge_inputs: GraphEdgeBuildInputs<'_>,
        facts: Option<&dyn TsFactLookup>,
        supplied_fact_policy: SuppliedFactPolicy,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        Self::build_with_plan_files_options_facts_and_rust_fixture_seeds(
            edge_inputs,
            facts,
            supplied_fact_policy,
            session,
            None,
        )
    }

    fn build_with_plan_files_options_facts_and_rust_fixture_seeds(
        edge_inputs: GraphEdgeBuildInputs<'_>,
        facts: Option<&dyn TsFactLookup>,
        supplied_fact_policy: SuppliedFactPolicy,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
        rust_fixture_seeds: Option<&rust_test_facts::RustFixtureSeeds>,
    ) -> Result<Self> {
        include!("builder_core/body.rs")
    }
}
