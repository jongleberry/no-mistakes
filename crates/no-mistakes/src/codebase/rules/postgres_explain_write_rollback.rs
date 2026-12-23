use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use super::postgres_held_client::project::project_graph;
pub(crate) use no_mistakes_postgres_rules::explain_write_rollback::{
    validate_options, CompiledOptions, Options,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub use no_mistakes_postgres_rules::explain_write_rollback::RULE_ID;

mod factories;
mod selection;
pub(in crate::codebase::rules) use factories::diagnostics_with_graph;
pub use factories::graph_plan;
pub use selection::required_files;
use selection::{selected_embedded_for_rule, selected_sql_for_rule};

fn resolve_unanalyzable(config: &NoMistakesConfig, rule: &RuleDef) -> Result<Unanalyzable> {
    let explicit = rule.options.get("unanalyzable").is_some()
        || rule.options.get("unanalyzableSql").is_some()
        || config.unanalyzable.is_some()
        || config.unanalyzable_sql.is_some();
    if explicit {
        Ok(config.effective_rule_analysis(rule)?.unanalyzable)
    } else {
        Ok(Unanalyzable::Advise)
    }
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_source_store(root, config, files, check_with_files_and_sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_sources_and_facts(root, config, files, sources, None, false)
        .map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    diagnostics(root, config, files, sources, facts, None, defer_suppression)
}

fn diagnostics(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
    graph: Option<&DepGraph>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let local_facts = match facts {
        Some(_) => None,
        None => {
            let paths = required_files(root, config, files, sources)?;
            let mut plan = CheckFactPlan {
                postgres_explain_write_rollback_paths: paths.clone(),
                ..Default::default()
            };
            let mut scoped = config.clone();
            scoped.rules.retain(|r| r.rule == RULE_ID);
            crate::codebase::postgres::assign_prepared_embedded_sql_options(&scoped, &mut plan)?;
            let fact_files = if plan.embedded_sql {
                files.to_vec()
            } else {
                paths.iter().cloned().collect()
            };
            Some(
                crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
                    root,
                    fact_files,
                    Vec::new(),
                    plan,
                    None,
                    Arc::clone(sources),
                ),
            )
        }
    };
    let facts = facts.or(local_facts.as_ref()).expect("prepared facts");
    let projected = graph.map(|graph| project_graph(root, graph, facts));
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let policy = resolve_unanalyzable(config, rule)?;
        let options: Options = rule.try_rule_options()?;
        let compiled = validate_options(&options)?;
        let mut findings = Vec::new();
        let mut unanalyzable = Vec::new();
        for path in selected_sql_for_rule(root, config, rule, &compiled, files, sources)? {
            let file = relative_slash_path(root, &path);
            let file_facts = facts.postgres().explain_write_rollback(&path)?;
            no_mistakes_postgres_rules::explain_write_rollback::evaluate(
                &file,
                file_facts,
                &mut findings,
                &mut unanalyzable,
            );
        }
        let factory_at = factories::lookup(projected.as_ref(), &compiled.transaction_factories);
        for path in selected_embedded_for_rule(root, config, rule, &compiled, files, sources)? {
            let file = relative_slash_path(root, &path);
            let embedded = facts.embedded_sql(&path, &compiled.embedded)?;
            no_mistakes_postgres_rules::explain_write_rollback::evaluate_embedded(
                &file,
                embedded,
                &compiled.rollback_helpers,
                &|offset| factory_at(&path, offset),
                &mut findings,
                &mut unanalyzable,
            );
        }
        if let Some(prefix) = &rule.message {
            for finding in findings.iter_mut().chain(unanalyzable.iter_mut()) {
                finding.message = format!("{prefix} {}", finding.message);
            }
        }
        if !defer_suppression {
            super::suppress_rule_findings_with_sources(root, &mut findings, sources.as_ref());
            super::suppress_rule_findings_with_sources(root, &mut unanalyzable, sources.as_ref());
        }
        diagnostics.findings.extend(findings);
        for finding in unanalyzable {
            diagnostics.unanalyzable(policy, finding);
        }
    }
    super::sort_findings(&mut diagnostics.findings);
    diagnostics.findings.dedup();
    super::sort_findings(&mut diagnostics.advisories);
    diagnostics.advisories.dedup();
    Ok(diagnostics)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
