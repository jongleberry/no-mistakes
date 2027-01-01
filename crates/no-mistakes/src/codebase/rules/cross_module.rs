//! Delegating facade for cross-module TS/JSX rules.

use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

pub(crate) const NEVER_REEXPORTS: &str = "no-placeholder-never-type-reexports";
pub(crate) const COMPONENT_SPREADS: &str = "playwright-consistent-component-attribute";
pub(crate) const RULES: [&str; 2] = [NEVER_REEXPORTS, COMPONENT_SPREADS];

pub(crate) fn configured(config: &NoMistakesConfig) -> bool {
    RULES.iter().any(|rule| config.rule_configured(rule))
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    configured(config).then(|| GraphBuildPlan {
        never_reexports: config.rule_configured(NEVER_REEXPORTS),
        component_spreads: config.rule_configured(COMPONENT_SPREADS),
        ..GraphBuildPlan::imports_and_workspace()
    })
}

pub(in crate::codebase::rules) fn validate_component_spreads(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .export_dep
        .cross_module_validate_component_spreads)(rule)
}

pub(crate) fn check(
    graph: &DepGraph,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    rule_id: &str,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::graph_policy()
        .export_dep
        .cross_module_check)(graph, config, facts, rule_id)
}
