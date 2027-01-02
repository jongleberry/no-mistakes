use crate::postgres::{EmbeddedSqlOptions, SqlObligationVerdict, SqlVerdictStatus};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_engine::SqlStatementFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Scan<'a> {
    pub(super) statements: Vec<&'a SqlStatementFileFacts>,
    pub(super) findings: Vec<RuleFinding>,
}

pub(super) fn scan<'a>(
    root: &Path,
    files: &[PathBuf],
    facts: &'a dyn SqlFactContext,
    profile: &EmbeddedSqlOptions,
    fail_unanalyzable: bool,
    advise_unanalyzable: bool,
) -> Result<Scan<'a>> {
    let mut out = Scan {
        statements: Vec::new(),
        findings: Vec::new(),
    };
    for path in files {
        if !no_mistakes_core::codebase::dependencies::extract::is_indexable(path) {
            continue;
        }
        let embedded = facts.embedded_sql(path, profile)?;
        let statements = facts.postgres_statements(path, Some(profile))?;
        out.statements.extend(statements.iter());
        if !fail_unanalyzable && !advise_unanalyzable {
            continue;
        }
        let rel = relative_slash_path(root, path);
        // One policy decision per executor, including calls with several
        // failed alternatives or an opaque suffix after a recovered prefix.
        let mut failures = std::collections::BTreeMap::new();
        for statement in statements.iter().filter(|s| s.parse_failed) {
            let sites = statement
                .variant_locations
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("missing prepared SQL locations for {rel}"))?;
            for (site, line) in statement.parse_failure_sites() {
                let source = sites
                    .position(site)
                    .and_then(|p| p.source_path.as_deref())
                    .unwrap_or(path);
                failures.entry(sites.call_index).or_insert((source, line));
            }
        }
        for (index, call) in embedded.calls.iter().enumerate() {
            let (file, line, reason, fix) = if call.is_unanalyzable() {
                (rel.clone(), call.line.max(1) as usize,
                    "executed SQL is not statically recoverable, so configured SQL count shapes cannot be counted completely",
                    "pass a SQL literal or trusted tagged template")
            } else if let Some(&(source, line)) = failures.get(&index) {
                (relative_slash_path(root, source), line,
                    "executed SQL could not be parsed completely, so configured SQL count shapes may be missing",
                    "rewrite the statement as parseable SQL")
            } else {
                continue;
            };
            let reason = facts.sql_unanalyzable_message(reason);
            let span = embedded
                .call_spans
                .get(index)
                .copied()
                .unwrap_or(call.execution_range);
            let cause = if call.is_unanalyzable() {
                crate::query_gap::unread_reason(call)
            } else {
                no_mistakes_postgres_engine::SqlResidualReason::InvalidSql
            };
            if fail_unanalyzable {
                let finding = RuleFinding {
                    rule: super::RULE_ID.to_string(),
                    file: file.clone(),
                    line,
                    message: format!(
                        "{file}:{line}: {reason}; {fix}, or set unanalyzableSql: ignore"
                    ),
                    import: None,
                    target: Some("unanalyzable".to_string()),
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                };
                out.findings.push(if file == rel {
                    crate::query_gap::record(facts, span, cause, finding)
                } else {
                    finding
                });
            }
            if advise_unanalyzable {
                facts.prepared().record_catalog_gap(
                    &rel,
                    span,
                    facts.application_index().unwrap_or_default(),
                    cause,
                );
                facts.record_sql_advisory(SqlObligationVerdict {
                    profile: profile.clone(),
                    rule: super::RULE_ID.into(),
                    application: None,
                    subcheck: "sql-counts".into(),
                    file: rel.clone(),
                    span,
                    status: SqlVerdictStatus::Abstain,
                    advisory: true,
                    evidence: None,
                    known_prefix: call.sql_text.clone(),
                    helper_lines: embedded
                        .imported_call_lines
                        .get(&span)
                        .cloned()
                        .unwrap_or_default(),
                    residual_reasons: vec![reason],
                });
            }
        }
    }
    Ok(out)
}
