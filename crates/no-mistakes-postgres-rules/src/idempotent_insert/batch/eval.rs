use super::{
    collect_parse_diagnostics, resolve_unanalyzable, BatchPolicyOptions, BatchReport, SqlInput,
};
use crate::idempotent_insert::{combined_triggers, Evaluation, Options, Policy, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{
    prepared::sql::{project, SqlDemand},
    CatalogCoverage, SchemaCatalog, SqlSchemaFileFacts, SqlStatementFileFacts,
};
use no_mistakes_rule_kernel::{
    disable_comments::matching_disable_directive,
    file_diagnostics::{AnalysisDiagnostics, Unanalyzable},
    finding::sort_findings,
};
use std::path::PathBuf;
use std::sync::Arc;

const SQL_DEMAND: SqlDemand = SqlDemand {
    postgres_body_bounds: false,
    postgres_bounds: false,
    postgres_catalog_usage: false,
    postgres_duplicate_keyed_lookups: false,
    postgres_grouping: false,
    postgres_index_probes: false,
    postgres_json_writes: false,
    postgres_lock_inventory: false,
    postgres_query_complexity: false,
    postgres_sql_failure_lines: false,
    postgres_view_uses: false,
};

pub fn evaluate_sql_batch(
    inputs: &[SqlInput],
    catalog: &SchemaCatalog,
    options: &BatchPolicyOptions,
) -> Result<BatchReport> {
    if catalog.coverage() != CatalogCoverage::Complete {
        bail!("catalog has ordering-only coverage; {RULE_ID} requires a complete schema catalog");
    }
    let (unanalyzable, explicit_policy) = resolve_unanalyzable(options)?;
    let policy = Policy::from(&Options {
        replay_safe_trigger_functions: options.replay_safe_trigger_functions.clone(),
        trigger_written_columns: options.trigger_written_columns.clone(),
        check_convergence: options.check_convergence,
        check_volatility: options.check_volatility,
        check_arbiter: options.check_arbiter,
        check_triggers: options.check_triggers,
        check_generated: options.check_generated,
        ..Options::default()
    });
    let mut schema_files: Vec<SqlSchemaFileFacts> = Vec::with_capacity(inputs.len());
    let mut statement_files: Vec<SqlStatementFileFacts> = Vec::with_capacity(inputs.len());
    let mut diagnostics = Vec::new();
    for (index, input) in inputs.iter().enumerate() {
        if input.file_name.trim().is_empty() {
            bail!("inputs[{index}].fileName must be a non-empty string");
        }
        let ordered_path = PathBuf::from(format!("{index:012}.sql"));
        let source: Arc<str> = Arc::from(input.sql.as_str());
        let (_, schema, statements, _, _) = project::<()>(
            &ordered_path,
            Ok(source),
            &SQL_DEMAND,
            true,
            true,
            false,
            |_| None,
        );
        let schema_facts = schema
            .unwrap()
            .expect("in-memory SQL projection")
            .as_ref()
            .clone();
        let mut stmt_vec = statements
            .unwrap()
            .expect("in-memory SQL statements")
            .as_ref()
            .clone();
        let stmt_facts = stmt_vec.pop().unwrap_or_default();
        collect_parse_diagnostics(
            &input.file_name,
            &schema_facts,
            &stmt_facts,
            &mut diagnostics,
        );
        schema_files.push(schema_facts);
        statement_files.push(stmt_facts);
    }
    let triggers = combined_triggers(&policy, Some(catalog), &statement_files);
    let evaluation = Evaluation::with_schema_catalog(
        &policy,
        &schema_files,
        Some(catalog),
        &triggers,
        unanalyzable == Unanalyzable::Report,
    );
    let mut report = BatchReport {
        findings: Vec::new(),
        advisories: Vec::new(),
        diagnostics,
    };
    for (index, (input, stmt_file)) in inputs.iter().zip(&statement_files).enumerate() {
        evaluation.evaluate(&input.file_name, stmt_file, |_, finding| {
            if !is_suppressed(&input.sql, finding.line) {
                report.findings.push(finding);
            }
        });
        if unanalyzable != Unanalyzable::Ignore {
            let mut schema_diags = AnalysisDiagnostics::default();
            crate::unanalyzable_schema::append_diagnostics(
                &schema_files[index],
                &input.file_name,
                RULE_ID,
                unanalyzable,
                explicit_policy,
                &mut schema_diags,
                None,
            );
            report.findings.extend(
                schema_diags
                    .findings
                    .into_iter()
                    .filter(|finding| !is_suppressed(&input.sql, finding.line)),
            );
            report.advisories.extend(
                schema_diags
                    .advisories
                    .into_iter()
                    .filter(|finding| !is_suppressed(&input.sql, finding.line)),
            );
        }
    }
    sort_findings(&mut report.findings);
    sort_findings(&mut report.advisories);
    Ok(report)
}

fn is_suppressed(source: &str, line: usize) -> bool {
    matching_disable_directive(source, Some(line.max(1) as u32), RULE_ID).is_some()
}
