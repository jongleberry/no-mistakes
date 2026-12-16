use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{EmbeddedSqlOptions, SqlObligationVerdict, SqlVerdictStatus};
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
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
        if !crate::codebase::dependencies::extract::is_indexable(path) {
            continue;
        }
        let embedded = facts.embedded_sql(path, profile)?;
        out.statements
            .extend(facts.postgres_statements(path, Some(profile))?.iter());
        if !fail_unanalyzable && !advise_unanalyzable {
            continue;
        }
        let rel = relative_slash_path(root, path);
        let reason = facts.sql_unanalyzable_message(
            "executed SQL is not statically recoverable, so configured SQL count shapes cannot be counted completely",
        );
        for (index, call) in embedded
            .calls
            .iter()
            .enumerate()
            .filter(|(_, call)| call.is_unanalyzable())
        {
            let line = call.line.max(1) as usize;
            if fail_unanalyzable {
                out.findings.push(RuleFinding {
                    rule: super::RULE_ID.to_string(),
                    file: rel.clone(),
                    line,
                    message: format!(
                        "{rel}:{line}: {reason}; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore"
                    ),
                    import: None,
                    target: Some("unanalyzable".to_string()),
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                });
            }
            if advise_unanalyzable {
                let span = embedded
                    .call_spans
                    .get(index)
                    .copied()
                    .unwrap_or(call.execution_range);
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
                    residual_reasons: vec![reason.clone()],
                });
            }
        }
    }
    Ok(out)
}
