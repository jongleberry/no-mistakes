use crate::codebase::dependencies::graph::GraphBuildPlan;
#[cfg(test)]
use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

mod application;
mod config_check;
mod first_import;
mod helpers;
mod prepared;
mod shared;
mod supplemental;
mod undecided;
pub use config_check::check_with_config;
pub(crate) use prepared::diagnostics_with_prepared_facts_and_graph;
pub use shared::{
    check_with_prepared_facts_and_graph, eligible_partial_graph_plan, PreparedConfig,
};
use shared::union_allowed_set;

pub const RULE_ID: &str = "forbidden-dependencies";

pub(in crate::codebase::rules) mod options;
mod selectors;
pub(in crate::codebase::rules) mod validate;
use options::Options;

/// Resolves the `DepGraph`'s `GraphConfigOptions` via default `--config`
/// discovery. Callers that already have an explicit `config_path` in scope
/// must use [`check_with_config`] instead, or a custom config changing
/// route/http/queue/dotnet/swift/terraform graph settings is silently
/// ignored for this rule's graph build.
pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    check_with_config(root, config, None, tsconfig_path)
}

/// Builds the graph plan with the historical default fallback for malformed
/// options. Check entrypoints should use [`try_graph_plan`] instead.
pub fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return None;
    }
    let opts_list: Vec<Options> = applications
        .iter()
        .map(|rule| rule.rule_options())
        .collect();
    let union_allowed = union_allowed_set(&opts_list);
    Some(GraphBuildPlan::from_allowed(union_allowed.as_ref()))
}

/// Fallible graph-plan construction for check, CLI, and N-API request paths.
pub fn try_graph_plan(config: &NoMistakesConfig) -> Result<Option<GraphBuildPlan>> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(None);
    }
    let opts_list: Vec<Options> = applications
        .iter()
        .map(|rule| rule.try_rule_options())
        .collect::<Result<_>>()?;
    let union_allowed = union_allowed_set(&opts_list);
    Ok(Some(GraphBuildPlan::from_allowed(union_allowed.as_ref())))
}

/// The findings of one application, without what `unanalyzable` only advises.
#[cfg(test)]
fn check_rule_application(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &crate::config::v2::schema::RuleDef,
    opts: &Options,
    graph: &DepGraph,
    scope: shared::ApplicationScope<'_>,
) -> Result<(
    Vec<RuleFinding>,
    Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>,
)> {
    let (diagnostics, dotnet) =
        application::application_diagnostics(root, config, rule, opts, graph, scope)?;
    Ok((diagnostics.findings, dotnet))
}

#[cfg(test)]
mod tests;
