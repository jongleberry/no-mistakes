use super::super::UnanalyzableSql;
use super::{CompiledOptions, RULE_ID};
use crate::postgres::{EmbeddedSqlKind, SqlEvidenceKind, SqlObligationVerdict, SqlVerdictStatus};
use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use anyhow::{Context, Result};
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::rules::PostgresFindings;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

const REWRITE: &str = "use a leading literal at the executor call, query(\"/* name */ \" + sql), or one local const initialized with that leading literal and passed directly: const statement = \"/* name */ \" + sql; query(statement); any tagged template with that literal head also qualifies in either position";

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    facts: &dyn SqlFactContext,
    observer: Option<&no_mistakes_core::diagnostics::InvocationObserver>,
) -> Result<PostgresFindings> {
    let prepared = facts.prepared();
    let mut findings = PostgresFindings::default();
    for path in files
        .iter()
        .filter(|path| no_mistakes_core::codebase::dependencies::extract::is_indexable(path))
    {
        let file = prepared
            .embedded_sql(path, &opts.embedded)
            .with_context(|| format!("{RULE_ID} failed to collect embedded SQL facts"))?;
        let rel = relative_slash_path(root, &file.path);
        let heads = prepared
            .ts
            .get(path)
            .and_then(|file| file.postgres().query_annotation_heads.as_deref());
        if let Some(observer) = observer {
            observer.increment("postgres.annotation.low.calls", file.calls.len() as u64);
        }
        for (call, span) in file.calls.iter().zip(&file.call_spans) {
            // A literal head proves nothing about a call whose receiver
            // lost its executor proof, even when the SQL is fully visible.
            let value = heads.and_then(|heads| heads.arguments.get(span));
            let heads = heads.filter(|_| call.unproven_receiver_evidence.is_none());
            let helper = heads.and_then(|heads| {
                heads.annotation_helper(*span, &opts.embedded.sql_literal_helpers)
            });
            use crate::postgres::query_annotation::heads::HeadProof;
            let visible = helper.map_or_else(
                || heads.is_some_and(|heads| heads.accepts(*span)),
                |proof| proof == HeadProof::Literal,
            );
            let definite_violation = helper.map_or_else(
                || heads.is_some_and(|heads| heads.proves_missing(*span)),
                |proof| proof == HeadProof::Missing,
            );
            let status = no_mistakes_postgres_rules::require_query_annotation::head_status(
                visible,
                definite_violation,
            );
            if status == SqlVerdictStatus::Abstain {
                prepared.record_annotation_head_gap(
                    path,
                    *span,
                    call.line,
                    &opts.embedded,
                    call.sql_text.as_deref().into_iter().chain(
                        call.variants
                            .iter()
                            .map(|variant| variant.sql_text.as_str()),
                    ),
                );
            }
            if facts.wants_sql_verdicts() {
                facts.record_sql_verdict(SqlObligationVerdict {
                    profile: opts.embedded.clone(),
                    rule: RULE_ID.to_string(),
                    application: None,
                    subcheck: "leading-annotation".to_string(),
                    file: rel.clone(),
                    span: *span,
                    status,
                    advisory: status == SqlVerdictStatus::Abstain
                        && opts.unanalyzable_sql == UnanalyzableSql::Advise,
                    evidence: match status {
                        SqlVerdictStatus::ProvenClear => Some(SqlEvidenceKind::VerifiedPrefix),
                        SqlVerdictStatus::Violation
                            if call.kind == EmbeddedSqlKind::Dynamic
                                || super::literal_helpers::prefix(prepared, path, *span)
                                    .is_some() =>
                        {
                            Some(SqlEvidenceKind::VerifiedPrefix)
                        }
                        SqlVerdictStatus::Violation => Some(SqlEvidenceKind::Exact),
                        SqlVerdictStatus::Abstain => None,
                    },
                    known_prefix: super::literal_helpers::prefix(prepared, path, *span)
                        .map(str::to_owned),
                    helper_lines: Vec::new(),
                    residual_reasons: if status == SqlVerdictStatus::Abstain {
                        vec![value.map_or_else(
                            || format!("leading annotation is not visible at effort low; {REWRITE}"),
                            |name| format!("leading annotation is not visible at effort low for `{name}`; {REWRITE}"),
                        )]
                    } else {
                        Vec::new()
                    },
                });
            }
            if definite_violation {
                findings.push_at(
                    super::missing_annotation_finding(&rel, call.line),
                    Some(span.0 as usize),
                );
            } else if !visible && opts.unanalyzable_sql == UnanalyzableSql::Report {
                findings.push_at(
                    crate::query_gap::record(
                        facts,
                        *span,
                        no_mistakes_postgres_engine::SqlResidualReason::OpaqueSqlTail,
                        RuleFinding {
                            causes: Vec::new(),
                            uncovered_lines: Vec::new(),
                            rule: RULE_ID.to_string(),
                            file: rel.clone(),
                            line: call.line as usize,
                            message: format!(
                            "{rel}:{}: query annotation is unanalyzable at effort low; {REWRITE}",
                            call.line
                        ),
                            import: None,
                            target: Some("annotation".to_string()),
                        },
                    ),
                    Some(span.0 as usize),
                );
            }
        }
    }
    findings.sort();
    Ok(findings)
}

#[cfg(test)]
mod tests;
