//! Binding-aware call policy facade projected from the prepared canonical graph.

use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, TsFactLookup};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = super::call_policy::FORBIDDEN_CALLS_RULE_ID;

#[doc(hidden)]
pub use super::call_policy::prepare_root_catalogs;
pub(crate) use super::call_policy::{argument_facts_covered, report_unresolved_vitest};
pub use super::call_policy::{
    configure_argument_facts, playwright_roots_configured, vitest_roots_configured,
    ArgumentFactScope,
};

pub(in crate::codebase::rules) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .export_dep
        .forbidden_calls_validate)(rule)
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    (super::rule_set::graph_policy()
        .export_dep
        .forbidden_calls_graph_plan)(config)
}

pub(crate) fn check_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    vitest: Option<&super::PreparedVitestProjectCatalog>,
    playwright: Option<&super::PreparedPlaywrightProjectCatalog>,
    graph_files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::graph_policy()
        .export_dep
        .forbidden_calls_check)(root, config, graph, vitest, playwright, graph_files, facts)
}

/// Compatibility probe for callers that only need to know whether any
/// forbidden-calls application requests argument facts. Prepared runners use
/// [`configure_argument_facts`] to retain each application's file scope.
/// Retained for public Rust API compatibility; its only internal callers are tests.
pub fn argument_facts_required(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications(RULE_ID)
        .iter()
        .any(|application| super::call_policy::requires_arguments(application))
}

#[cfg(test)]
mod argument_rule_tests;
