#[path = "builder_core/compact.rs"]
mod builder_core_compact;
#[path = "builder_core/callable_nodes.rs"]
mod builder_core_callable_nodes;
#[path = "builder_core/components.rs"]
mod builder_core_components;
pub(crate) use builder_core_components::{
    load_playwright_projects_for_server, resolved_playwright_route_refs,
};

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

/// Resolve resource gaps against the query's own visible files and tsconfig.
/// Keep parser facts independent of which projection reads them.
pub(crate) fn missing_component_resource(
    root: &Path,
    file: &Path,
    facts: &TsFileFacts,
    files: &GraphFiles,
    resolver: &dyn ImportResolution,
) -> Option<String> {
    if !facts.component_scripts.is_empty() {
        let scripts = builder_core_components::Scripts::resolve(root, file, facts, files, resolver);
        if let Some((_, reason)) = scripts.missing.into_iter().next() {
            return Some(reason);
        }
    }
    files.angular_resource_targets(file, &facts.angular_resources)
        .find_map(|(rel, target)| {
            target.is_none().then(|| GraphFiles::missing_angular_resource_message(rel))
        })
}
