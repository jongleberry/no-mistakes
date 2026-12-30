use super::{check_with_prepared_facts_graph_and_session, PreparedFactsGraphRequest};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use no_mistakes_core::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::Path;

pub(crate) fn check_with_prepared_facts_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig: &TsConfig,
    tsconfig_catalog: &TsConfigCatalog,
    shared: &CheckFactMap,
    session: &std::sync::Arc<no_mistakes_core::codebase::analysis_session::AnalysisSession>,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Result<Vec<super::RuleFinding>> {
    let graph = no_mistakes_core::perf_trace::trace(
        "test_no_unmocked_dynamic_imports.graph_build",
        || {
            DepGraph::build_with_complete_check_facts_and_session(
            no_mistakes_core::codebase::dependencies::graph::CompleteCheckFactGraphBuildRequest {
                root,
                tsconfig,
                tsconfig_catalog,
                plan: GraphBuildPlan::imports_and_workspace(),
                files: shared.graph_file_universe().to_vec(),
                config_path: None,
                facts: shared,
            },
            session.clone(),
        )
        },
    )?;
    check_with_prepared_facts_graph_and_session(PreparedFactsGraphRequest {
        root,
        config,
        tsconfig_catalog,
        shared,
        graph: &graph,
        session,
        sources,
        defer_suppression: false,
    })
}
