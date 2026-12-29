//! The check runner's entry, over the facts and graph it has prepared.
use super::application::application_diagnostics;
use super::options::Options;
use super::shared::{
    application_scope, report_dotnet_diagnostics, union_allowed_set, validate_shared_graph_plan,
    ApplicationScope, PreparedConfig,
};
use super::RULE_ID;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics};
use std::path::Path;

/// Also returns what `options.unanalyzable: advise` leaves as advisories.
pub(crate) fn diagnostics_with_prepared_facts_and_graph(
    root: &Path,
    config: &NoMistakesConfig,
    prepared: PreparedConfig<'_>,
    shared: &crate::codebase::check_facts::CheckFactMap,
    prepared_graph: Option<&crate::codebase::dependencies::graph::PreparedGraphConfig>,
    inferred_roots: Option<&crate::codebase::config::InferredRoots>,
    graph: &DepGraph,
) -> Result<AnalysisDiagnostics> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    let opts_list: Vec<Options> = applications
        .iter()
        .map(|rule| rule.try_rule_options())
        .collect::<Result<_>>()?;
    let plan = GraphBuildPlan::from_allowed(union_allowed_set(&opts_list).as_ref()).without_jsdoc_imports();
    validate_shared_graph_plan(root, prepared.path, shared, prepared_graph, plan)?;
    let file_universe = shared
        .graph_file_universe()
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut dotnet_diagnostics = Vec::new();
    for (rule, opts) in applications.iter().zip(opts_list.iter()) {
        let (app, app_diags) = application_diagnostics(
            root,
            config,
            rule,
            opts,
            graph,
            ApplicationScope {
                facts: Some(shared),
                ..application_scope(inferred_roots, Some(&file_universe), prepared.sources)
            },
        )?;
        diagnostics.append(app);
        dotnet_diagnostics.extend(app_diags);
    }
    report_dotnet_diagnostics(root, dotnet_diagnostics, prepared.session)?;
    Ok(sorted(diagnostics))
}
