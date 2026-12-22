use super::super::RULE_ID;

use no_mistakes_postgres_engine::statements::SqlFactSite;
use no_mistakes_postgres_engine::{
    EmbeddedSqlOptions, SqlObligationVerdict, SqlStatementFileFacts, SqlVerdictStatus,
};

use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) mod anchors;
pub use anchors::{call_anchors, CallAnchor};

/// How a columnless insert with unknown positions follows `unanalyzableSql`.
pub enum PositionalUncertainty<'a> {
    Report,
    Advise(&'a dyn Fn(SqlObligationVerdict), &'a EmbeddedSqlOptions),
    Ignore,
}

/// Source text, executor anchors, and the column-order policy for one file.
pub struct WriteScan<'a, 'b> {
    pub source: Option<&'a str>,
    pub anchors: &'a [Option<CallAnchor>],
    pub uncertainty: &'a PositionalUncertainty<'b>,
}

#[derive(Clone, Copy)]
pub(super) enum UnprovenWrite {
    Positional,
    UnknownWidth,
    CreationNamespace,
    SchemaMove,
    MissingBaseline,
    SearchPath,
    UnqualifiedSchema,
    GuardedColumn,
}

pub(super) fn emit_unproven(
    emit: &mut super::EmitWrite<'_>,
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
                emit(
                    statement,
                    SqlFactSite::Write(*write_index),
                    scan.source,
                    unproven_finding(file, *line, table, *reason),
                );
            }
        }
        PositionalUncertainty::Advise(facts, profile) => {
            for (line, table, _, reason) in sites {
                facts(advisory(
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
        UnprovenWrite::SchemaMove => format!(
            "{file}:{line}: a later SET SCHEMA leaves the definition of `{table}` uncertain at this write; specify the source schema and table definition or set unanalyzableSql: ignore"
        ),
        UnprovenWrite::CreationNamespace => format!(
            "{file}:{line}: write to `{table}` cannot be checked because the catalog does not establish whether CREATE TABLE IF NOT EXISTS ran; specify the table schema in the catalog and migration, or set unanalyzableSql: ignore"
        ),
        UnprovenWrite::MissingBaseline => format!(
            "{file}:{line}: write to `{table}` cannot be checked because ALTER TABLE IF EXISTS may have added a column to an untracked table. Include the original CREATE TABLE, supply a complete catalog or set unanalyzableSql: ignore"
        ),
        UnprovenWrite::SearchPath => format!(
            "{file}:{line}: write to `{table}` may assign a generated or trigger-maintained column because search_path leaves the table schema unresolved; qualify the table name or set unanalyzableSql: ignore"
        ),
        UnprovenWrite::UnqualifiedSchema => format!(
            "{file}:{line}: write to `{table}` may assign a generated or trigger-maintained column on an unqualified table definition whose schema is unresolved; qualify the CREATE TABLE, supply schemaCatalogPath with a schema, or set unanalyzableSql: ignore"
        ),
        UnprovenWrite::GuardedColumn => format!(
            "{file}:{line}: write to `{table}` cannot be checked because a later guarded ADD COLUMN leaves the earlier generated status uncertain; supply the earlier column definition or set unanalyzableSql: ignore"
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
            | UnprovenWrite::SchemaMove
            | UnprovenWrite::MissingBaseline
            | UnprovenWrite::SearchPath
            | UnprovenWrite::UnqualifiedSchema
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
            UnprovenWrite::SchemaMove => format!(
                "a later SET SCHEMA leaves the earlier definition of `{table}` uncertain"
            ),
            UnprovenWrite::CreationNamespace => format!(
                "the catalog does not establish whether CREATE TABLE IF NOT EXISTS ran for `{table}`"
            ),
            UnprovenWrite::MissingBaseline => {
                format!("the baseline does not establish whether `{table}` existed before ALTER TABLE IF EXISTS")
            }
            UnprovenWrite::SearchPath => {
                format!("search_path leaves the schema of write target `{table}` unresolved")
            }
            UnprovenWrite::UnqualifiedSchema => format!(
                "the schema of the unqualified table definition matching `{table}` is unresolved"
            ),
            UnprovenWrite::GuardedColumn => format!(
                "a later guarded ADD COLUMN leaves generated status uncertain for `{table}`"
            ),
        }],
    }
}

#[cfg(test)]
mod tests;
