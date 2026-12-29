use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::Path;

pub const RULE_ID: &str = "nextjs-no-interrupt-below-loading";

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls: true,
        jsx_renders: true,
        ..Default::default()
    })
}

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    graph: &DepGraph,
    sources: Option<&SourceStore>,
    inferred: Option<&InferredRoots>,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::web().nextjs_interrupt_check)(
        root, config, shared, graph, sources, inferred, session,
    )
}
