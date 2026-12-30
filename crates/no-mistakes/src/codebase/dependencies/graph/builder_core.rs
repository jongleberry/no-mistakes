#[path = "builder_core/components.rs"]
mod builder_core_components;

impl DepGraph {
    fn build_with_plan_files_options_and_facts(
        edge_inputs: GraphEdgeBuildInputs<'_>,
        facts: Option<&dyn TsFactLookup>,
        supplied_fact_policy: SuppliedFactPolicy,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        Self::build_with_fixture_policy(
            edge_inputs,
            facts,
            supplied_fact_policy,
            session,
            false,
        )
    }

    fn build_with_fixture_policy(
        edge_inputs: GraphEdgeBuildInputs<'_>,
        facts: Option<&dyn TsFactLookup>,
        supplied_fact_policy: SuppliedFactPolicy,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
        defer_fixtures: bool,
    ) -> Result<Self> {
        include!("builder_core/body.rs")
    }
}
