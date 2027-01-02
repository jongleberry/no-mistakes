//! Graph and policy rules registered directly above `no-mistakes-core`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::rules::no_single_enqueue_in_loop::modules::ModuleCatalog;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::SuppressedFinding;
use std::path::{Path, PathBuf};

pub mod boundary;
pub use boundary::BoundaryRules;
pub mod export_dep;
pub use export_dep::ExportDepRules;
pub mod lint_config;
pub use lint_config::LintConfigRules;
pub mod policy;
pub use policy::PolicyRules;

mod fallback;
pub(super) use fallback::CORE_FALLBACK;

#[cfg(test)]
mod tests;

pub type QueryReachedPerItemCheck = fn(
    &Path,
    &NoMistakesConfig,
    &DepGraph,
    &CheckFactMap,
    Option<&SourceStore>,
    Option<&AnalysisSession>,
    &mut Vec<SuppressedFinding>,
) -> Result<Vec<RuleFinding>>;

pub type EntrypointEffectBarrierCheck = fn(
    &Path,
    &NoMistakesConfig,
    &DepGraph,
    &CheckFactMap,
    Option<&SourceStore>,
    Option<&InferredRoots>,
    Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>>;

pub type NoSingleEnqueueCheck = fn(
    &Path,
    &NoMistakesConfig,
    Option<&DepGraph>,
    &CheckFactMap,
    Option<ModuleCatalog<'_>>,
) -> Result<Vec<RuleFinding>>;

pub type UnconstructedErrorClassCheck =
    fn(&Path, &NoMistakesConfig, &DepGraph) -> Result<AnalysisDiagnostics>;

pub type RequiredEntrypointReachabilityCheck = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &DepGraph,
    Option<&InferredRoots>,
    Option<&SourceStore>,
) -> Result<Vec<RuleFinding>>;

pub type RetryIdempotencyCollectProgram = for<'a> fn(
    &str,
    &oxc_ast::ast::Program<'a>,
    Option<&oxc_semantic::Semantic<'a>>,
) -> Box<dyn std::any::Any + Send + Sync>;

pub struct GraphPolicyRules {
    pub query_reached_per_item_validate: fn(&RuleDef, &NoMistakesConfig) -> Result<()>,
    pub query_reached_per_item_check: QueryReachedPerItemCheck,
    pub entrypoint_effect_barrier_validate: fn(&RuleDef, &NoMistakesConfig) -> Result<()>,
    pub entrypoint_effect_barrier_check: EntrypointEffectBarrierCheck,
    pub no_single_enqueue_validate: fn(&RuleDef) -> Result<()>,
    pub no_single_enqueue_demands_analysis: fn(&NoMistakesConfig) -> bool,
    pub no_single_enqueue_graph_plan: fn(&NoMistakesConfig) -> Option<GraphBuildPlan>,
    pub no_single_enqueue_check: NoSingleEnqueueCheck,
    pub retry_idempotency_validate: fn(&RuleDef) -> Result<()>,
    pub retry_idempotency_collect_program: RetryIdempotencyCollectProgram,
    pub retry_idempotency_check: fn(
        &super::super::host::GraphRuleRequest<'_>,
        Option<&AnalysisSession>,
    ) -> Result<AnalysisDiagnostics>,
    pub unconstructed_error_class_validate: fn(&RuleDef) -> Result<()>,
    pub unconstructed_error_class_check: UnconstructedErrorClassCheck,
    pub required_entrypoint_reachability_validate: fn(&RuleDef) -> Result<()>,
    pub required_entrypoint_reachability_check: RequiredEntrypointReachabilityCheck,
    pub export_dep: ExportDepRules,
    pub policy: PolicyRules,
    pub boundary: BoundaryRules,
    pub lint_config: LintConfigRules,
}
