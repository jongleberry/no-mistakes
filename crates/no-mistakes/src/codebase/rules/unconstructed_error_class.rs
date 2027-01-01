use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::rules::rule_set;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::Path;

pub const RULE_ID: &str = "unconstructed-error-class";

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls: true,
        extends: true,
        ..Default::default()
    })
}

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (rule_set::graph_policy().unconstructed_error_class_validate)(rule)
}

pub(crate) fn check_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
) -> Result<AnalysisDiagnostics> {
    (rule_set::graph_policy().unconstructed_error_class_check)(root, config, graph)
}
