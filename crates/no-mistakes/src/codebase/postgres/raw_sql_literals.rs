//! Single-pass TS/JS extractor for raw SQL literals in `postgres-sql-statement-policy`.
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::postgres_analysis::scans::RawSqlLiteralScan;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_engine::sql_statement_policy::{self, RawSqlExemptCall};
use oxc_ast::ast::Program;
use oxc_semantic::SemanticBuilder;
use std::path::Path;
use std::sync::Arc;

mod exempt;
mod render;
mod visit;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RawSqlLiteralSite {
    pub(crate) line: usize,
    pub(crate) span_start: usize,
    pub(crate) span_end: usize,
}

pub(crate) fn configure_scans(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &mut CheckFactPlan,
) -> Result<()> {
    for rule in config.rule_applications(sql_statement_policy::RULE_ID) {
        if let Some(scan) = RawSqlLiteralScan::for_rule(root, config, rule)? {
            plan.postgres_raw_sql_literal_scans.push(Arc::new(scan));
        }
    }
    if !plan.postgres_raw_sql_literal_scans.is_empty() {
        plan.postgres_exact_locations = true;
    }
    Ok(())
}

pub(crate) fn collect_for_plan(
    root: &Path,
    path: &Path,
    source: &str,
    program: &Program<'_>,
    plan: &CheckFactPlan,
) -> Vec<(Vec<RawSqlExemptCall>, Vec<RawSqlLiteralSite>)> {
    let mut configs: Vec<Vec<RawSqlExemptCall>> = plan
        .postgres_raw_sql_literal_scans
        .iter()
        .filter(|scan| scan.includes(root, path))
        .map(|scan| scan.exempt_calls().to_vec())
        .collect();
    if configs.is_empty() {
        return Vec::new();
    }
    configs.sort();
    configs.dedup();
    let semantic = SemanticBuilder::new().build(program).semantic;
    let scoping = semantic.scoping();
    configs
        .into_iter()
        .map(|exempt_calls| {
            let sites = visit::collect_with_scoping(program, source, scoping, &exempt_calls);
            (exempt_calls, sites)
        })
        .collect()
}
