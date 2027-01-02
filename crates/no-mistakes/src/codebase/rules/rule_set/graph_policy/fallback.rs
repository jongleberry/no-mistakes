//! Fallback stubs used only when `no-mistakes-core` library tests run without the facade.

use super::GraphPolicyRules;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::rules::no_single_enqueue_in_loop::{modules::ModuleCatalog, RULE_ID};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::SuppressedFinding;
use std::path::{Path, PathBuf};

fn noop_validate(_: &RuleDef) -> Result<()> {
    Ok(())
}

fn noop_validate_with_config(_: &RuleDef, _: &NoMistakesConfig) -> Result<()> {
    Ok(())
}

fn noop_query_reached_per_item(
    _: &Path,
    _: &NoMistakesConfig,
    _: &DepGraph,
    _: &CheckFactMap,
    _: Option<&SourceStore>,
    _: Option<&AnalysisSession>,
    _: &mut Vec<SuppressedFinding>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_entrypoint_effect_barrier(
    _: &Path,
    _: &NoMistakesConfig,
    _: &DepGraph,
    _: &CheckFactMap,
    _: Option<&SourceStore>,
    _: Option<&InferredRoots>,
    _: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn fallback_no_single_enqueue_demands(config: &NoMistakesConfig) -> bool {
    config.rule_configured(RULE_ID)
}

fn fallback_no_single_enqueue_graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls: true,
        ..GraphBuildPlan::default()
    })
}

fn noop_no_single_enqueue(
    _: &Path,
    _: &NoMistakesConfig,
    _: Option<&DepGraph>,
    _: &CheckFactMap,
    _: Option<ModuleCatalog<'_>>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_unconstructed_error_class(
    _: &Path,
    _: &NoMistakesConfig,
    _: &DepGraph,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_retry_idempotency_collect(
    _: &str,
    _: &oxc_ast::ast::Program<'_>,
    _: Option<&oxc_semantic::Semantic<'_>>,
) -> Box<dyn std::any::Any + Send + Sync> {
    Box::new(())
}

fn noop_retry_idempotency_check(
    _: &crate::codebase::rules::host::GraphRuleRequest<'_>,
    _: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_required_entrypoint_reachability(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &DepGraph,
    _: Option<&InferredRoots>,
    _: Option<&SourceStore>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

pub(in super::super) static CORE_FALLBACK: GraphPolicyRules = GraphPolicyRules {
    query_reached_per_item_validate: noop_validate_with_config,
    query_reached_per_item_check: noop_query_reached_per_item,
    entrypoint_effect_barrier_validate: noop_validate_with_config,
    entrypoint_effect_barrier_check: noop_entrypoint_effect_barrier,
    no_single_enqueue_validate: noop_validate,
    no_single_enqueue_demands_analysis: fallback_no_single_enqueue_demands,
    no_single_enqueue_graph_plan: fallback_no_single_enqueue_graph_plan,
    no_single_enqueue_check: noop_no_single_enqueue,
    retry_idempotency_validate: noop_validate,
    retry_idempotency_collect_program: noop_retry_idempotency_collect,
    retry_idempotency_check: noop_retry_idempotency_check,
    unconstructed_error_class_validate: noop_validate,
    unconstructed_error_class_check: noop_unconstructed_error_class,
    required_entrypoint_reachability_validate: noop_validate,
    required_entrypoint_reachability_check: noop_required_entrypoint_reachability,
    export_dep: super::export_dep::CORE_FALLBACK,
    policy: super::policy::CORE_FALLBACK,
    boundary: super::boundary::CORE_FALLBACK,
    lint_config: super::lint_config::CORE_FALLBACK,
};
