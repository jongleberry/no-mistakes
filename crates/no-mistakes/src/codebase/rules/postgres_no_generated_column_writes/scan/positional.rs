use super::super::RULE_ID;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::statements::SqlFactSite;
use crate::codebase::postgres::{
    EmbeddedSqlOptions, SqlObligationVerdict, SqlStatementFileFacts, SqlVerdictStatus,
};
use crate::codebase::rules::{PostgresFindings, VariantFindingDedup};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) mod anchors;
pub(super) use anchors::{call_anchors, CallAnchor};

/// How a columnless insert with unknown positions follows `unanalyzableSql`.
pub(super) enum PositionalUncertainty<'a> {
    Report,
    Advise(&'a dyn SqlFactContext, &'a EmbeddedSqlOptions),
    Ignore,
}

/// Source text, executor anchors, and the column-order policy for one file.
pub(super) struct WriteScan<'a, 'b> {
    pub(super) source: Option<&'a str>,
    pub(super) anchors: &'a [Option<CallAnchor>],
    pub(super) uncertainty: &'a PositionalUncertainty<'b>,
}

#[derive(Clone, Copy)]
pub(super) enum UnprovenWrite {
    Positional,
    UnknownWidth,
    CreationNamespace,
    SearchPath,
    GuardedColumn,
}

pub(super) fn emit_unproven(
    findings: &mut PostgresFindings,
    dedup: &mut VariantFindingDedup<'_>,
    statement: &SqlStatementFileFacts,
    file: &str,
    sites: &[(usize, String, usize, UnprovenWrite)],
    scan: &WriteScan<'_, '_>,
    statement_index: usize,
) {
    let anchor = scan.anchors.get(statement_index).and_then(Option::as_ref);
    match scan.uncertainty {
        PositionalUncertainty::Ignore => {}
        PositionalUncertainty::Report => {
            for (line, table, write_index, reason) in sites {
                dedup.push(
                    findings,
                    statement,
                    SqlFactSite::Write(*write_index),
                    scan.source,
                    unproven_finding(file, *line, table, *reason),
                );
            }
        }
        PositionalUncertainty::Advise(facts, profile) => {
            for (line, table, _, reason) in sites {
                facts.record_sql_advisory(advisory(
                    profile,
                    file,
                    scan.source.unwrap_or(""),
                    *line,
                    table,
                    anchor,
                    *reason,
                ));
            }
        }
    }
}

fn unproven_finding(file: &str, line: usize, table: &str, reason: UnprovenWrite) -> RuleFinding {
    let message = match reason {
        UnprovenWrite::Positional => format!(
            "{file}:{line}: columnless insert into `{table}` cannot be checked because its \
column order is unknown; name the columns explicitly so a generated or \
trigger-maintained column can be ruled out, or set unanalyzableSql: ignore"
        ),
        UnprovenWrite::UnknownWidth => format!(
            "{file}:{line}: columnless insert into `{table}` cannot be checked because its \
source width is unknown; name the columns explicitly so a generated or \
trigger-maintained column can be ruled out, or set unanalyzableSql: ignore"
        ),
        UnprovenWrite::CreationNamespace => format!(
            "{file}:{line}: write to `{table}` cannot be checked because the catalog does not establish whether CREATE TABLE IF NOT EXISTS ran; specify the table schema in the catalog and migration, or set unanalyzableSql: ignore"
        ),
        UnprovenWrite::SearchPath => format!(
            "{file}:{line}: write to `{table}` may assign a generated or trigger-maintained column because search_path leaves the table schema unresolved; qualify the table name or set unanalyzableSql: ignore"
        ),
        UnprovenWrite::GuardedColumn => format!(
            "{file}:{line}: write to `{table}` cannot be checked because a later ADD COLUMN IF NOT EXISTS leaves whether the column is already generated uncertain; remove the guard or set unanalyzableSql: ignore"
        ),
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message,
        import: None,
        target: Some("unanalyzable".to_string()),
    }
}

fn advisory(
    profile: &EmbeddedSqlOptions,
    file: &str,
    source: &str,
    line: usize,
    table: &str,
    anchor: Option<&CallAnchor>,
    reason: UnprovenWrite,
) -> SqlObligationVerdict {
    SqlObligationVerdict {
        profile: profile.clone(),
        rule: RULE_ID.to_string(),
        application: None,
        subcheck: match reason {
            UnprovenWrite::Positional | UnprovenWrite::UnknownWidth => "positional-column-order",
            UnprovenWrite::CreationNamespace
            | UnprovenWrite::SearchPath
            | UnprovenWrite::GuardedColumn => "generated-write",
        }
        .to_string(),
        file: file.to_string(),
        span: anchor
            .map(|anchor| anchor.span)
            .unwrap_or_else(|| anchors::line_span(source, line)),
        status: SqlVerdictStatus::Abstain,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: anchor
            .map(|anchor| anchor.helper_lines.clone())
            .unwrap_or_default(),
        residual_reasons: vec![match reason {
            UnprovenWrite::Positional => format!(
                "an explicit column list is required for `{table}` because its column order is unknown"
            ),
            UnprovenWrite::UnknownWidth => format!(
                "an explicit column list is required for `{table}` because its source width is unknown"
            ),
            UnprovenWrite::CreationNamespace => format!(
                "the catalog does not establish whether CREATE TABLE IF NOT EXISTS ran for `{table}`"
            ),
            UnprovenWrite::SearchPath => {
                format!("search_path leaves the schema of write target `{table}` unresolved")
            }
            UnprovenWrite::GuardedColumn => format!(
                "a later ADD COLUMN IF NOT EXISTS leaves generated status uncertain for `{table}`"
            ),
        }],
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
