//! Host facade for the opt-in `no-fresh-idempotency-key-in-retry` check.

use super::host::GraphRuleRequest;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::any::Any;

pub const RULE_ID: &str = "no-fresh-idempotency-key-in-retry";

#[doc(hidden)]
pub fn demands_analysis(config: &NoMistakesConfig) -> bool {
    !config.rule_applications(RULE_ID).is_empty()
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    demands_analysis(config).then(|| GraphBuildPlan {
        imports: true,
        ..GraphBuildPlan::default()
    })
}

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy().retry_idempotency_validate)(rule)
}

pub(crate) fn collect_program_opaque(
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Box<dyn Any + Send + Sync> {
    (super::rule_set::graph_policy().retry_idempotency_collect_program)(source, program, semantic)
}

pub(crate) fn check_with_graph(
    request: &GraphRuleRequest<'_>,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::graph_policy().retry_idempotency_check)(request, session)
}
