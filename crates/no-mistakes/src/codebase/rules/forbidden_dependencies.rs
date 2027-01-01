//! Delegating facade for `forbidden-dependencies`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, PreparedGraphConfig};
use crate::codebase::dependencies::{relationship_filter, EdgeKind, RelationshipArg};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use std::path::Path;

pub const RULE_ID: &str = "forbidden-dependencies";

pub struct PreparedConfig<'a> {
    pub path: Option<&'a Path>,
    pub sources: Option<&'a SourceStore>,
    pub session: Option<&'a AnalysisSession>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PlanOptions {
    relationships: Vec<RelationshipArg>,
    include_type_imports: bool,
}

impl Default for PlanOptions {
    fn default() -> Self {
        Self {
            relationships: Vec::new(),
            include_type_imports: true,
        }
    }
}

fn union_allowed_set(opts_list: &[PlanOptions]) -> Option<HashSet<EdgeKind>> {
    let mut union = HashSet::new();
    for opts in opts_list {
        let mut set = relationship_filter(&opts.relationships)?;
        if !opts.include_type_imports {
            set.remove(&EdgeKind::TypeImport);
            set.remove(&EdgeKind::WorkspaceTypeImport);
        }
        union.extend(set);
    }
    (!union.is_empty()).then_some(union)
}

pub(in crate::codebase::rules) fn validate_rule(rule: &RuleDef, root: &Path) -> Result<()> {
    (super::rule_set::graph_policy()
        .export_dep
        .forbidden_dependencies_validate)(rule, root)
}

/// Resolves the `DepGraph`'s `GraphConfigOptions` via default `--config`
/// discovery. Callers that already have an explicit `config_path` in scope
/// must use [`check_with_config`] instead.
pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    check_with_config(root, config, None, tsconfig_path)
}

/// Same as [`check`], but resolves the `DepGraph`'s `GraphConfigOptions`
/// from an explicit `--config` path instead of default discovery.
pub fn check_with_config(
    root: &Path,
    config: &NoMistakesConfig,
    config_path: Option<&Path>,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy()
        .export_dep
        .forbidden_dependencies_check_with_config)(root, config, config_path, tsconfig_path)
}

/// Builds the graph plan with the historical default fallback for malformed
/// options. Check entrypoints should use [`try_graph_plan`] instead.
pub fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return None;
    }
    let opts_list: Vec<PlanOptions> = applications
        .iter()
        .map(|rule| rule.rule_options())
        .collect();
    Some(GraphBuildPlan::from_allowed(union_allowed_set(&opts_list).as_ref()).without_jsdoc_imports())
}

/// Fallible graph-plan construction for check, CLI, and N-API request paths.
pub fn try_graph_plan(config: &NoMistakesConfig) -> Result<Option<GraphBuildPlan>> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(None);
    }
    let opts_list: Vec<PlanOptions> = applications
        .iter()
        .map(|rule| rule.try_rule_options())
        .collect::<Result<_>>()?;
    Ok(Some(
        GraphBuildPlan::from_allowed(union_allowed_set(&opts_list).as_ref())
            .without_jsdoc_imports(),
    ))
}

pub fn eligible_partial_graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    try_graph_plan(config)
        .ok()
        .flatten()
        .filter(|plan| plan.is_lazy_import_plan())
}

pub(crate) fn diagnostics_with_prepared_facts_and_graph(
    root: &Path,
    config: &NoMistakesConfig,
    prepared: PreparedConfig<'_>,
    shared: &CheckFactMap,
    prepared_graph: Option<&PreparedGraphConfig>,
    inferred_roots: Option<&InferredRoots>,
    graph: &DepGraph,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::graph_policy()
        .export_dep
        .forbidden_dependencies_diagnostics)(
        root,
        config,
        prepared,
        shared,
        prepared_graph,
        inferred_roots,
        graph,
    )
}

pub fn check_with_prepared_facts_and_graph(
    root: &Path,
    config: &NoMistakesConfig,
    prepared: PreparedConfig<'_>,
    shared: &CheckFactMap,
    prepared_graph: Option<&PreparedGraphConfig>,
    inferred_roots: Option<&InferredRoots>,
    graph: &DepGraph,
) -> Result<Vec<RuleFinding>> {
    let diagnostics = diagnostics_with_prepared_facts_and_graph(
        root,
        config,
        prepared,
        shared,
        prepared_graph,
        inferred_roots,
        graph,
    )?;
    Ok(diagnostics.findings)
}
