use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use crate::fx::FxHashSet;
use anyhow::Result;
use no_mistakes_postgres_rules::held_client::options::{compile_options, Options};
use std::path::Path;

mod project;
mod project_calls;

pub use no_mistakes_postgres_rules::held_client::RULE_ID;

pub(crate) fn validate_options(rule: &RuleDef) -> Result<()> {
    let options = rule.strict_rule_options::<Options>()?;
    compile_options(&options).map(drop)
}

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(diagnostics);
    }
    let root = normalize_path(root);
    let projected = project::project_graph(&root, graph, facts);
    for application in applications {
        let options = application.try_rule_options::<Options>()?;
        let compiled = compile_options(&options)?;
        let selected_paths =
            super::selected_rule_files(&root, config, application, facts.graph_file_universe())?;
        let selected_ids: FxHashSet<_> = selected_paths
            .iter()
            .filter_map(|path| projected.file_id(&normalize_path(path)))
            .collect();
        let findings = no_mistakes_postgres_rules::held_client::check(
            &projected.project,
            &compiled,
            &selected_ids,
            application.message.as_deref(),
        );
        diagnostics.findings.extend(findings);
    }
    diagnostics.findings.sort();
    Ok(diagnostics)
}
