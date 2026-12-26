//! Narrow syntactic projections cover PostgreSQL utility grammar gaps without
//! pretending unsupported statements have an unrelated AST shape.
use crate::migration::table_events::Positions;
use crate::parse::{normalize_copy_data_for_tokens, unicode::tokenize_raw_unicode};
use crate::types::{SqlPolicyClause, SqlPolicyClauseUse, SqlSchemaFileFacts, SqlStatementKind};
use sqlparser::tokenizer::TokenWithSpan;

mod atomic;
pub(in crate::migration) use atomic::conditional_action;
mod kinds;
mod settings;
mod statement_head;
pub(in crate::migration) use statement_head::statement_start;
mod spans;
use kinds::{new_kind, word};
pub(super) use spans::PolicySpans;

pub const SUPPORTED_KINDS: &[&str] = &[
    "CREATE TABLE",
    "ALTER TABLE",
    "CREATE INDEX",
    "CREATE VIEW",
    "TRUNCATE",
    "DROP INDEX",
    "DROP VIEW",
    "CREATE DATABASE",
    "DROP DATABASE",
    "ALTER DATABASE",
    "ALTER SYSTEM",
    "CREATE SCHEMA",
    "ALTER SCHEMA",
    "DROP SCHEMA",
    "CREATE TRIGGER",
    "DROP TRIGGER",
    "CREATE FUNCTION",
    "CREATE PROCEDURE",
    "DROP FUNCTION",
    "DROP PROCEDURE",
    "DROP TABLE",
    "CREATE TYPE",
    "DROP TYPE",
    "ALTER VIEW",
    "ALTER TRIGGER",
    "ALTER FUNCTION",
    "ALTER PROCEDURE",
    "ALTER INDEX",
    "ALTER TYPE",
];

pub const TRANSACTION_CONTROL_KINDS: &[&str] = &[
    "BEGIN",
    "START TRANSACTION",
    "COMMIT",
    "END",
    "ROLLBACK",
    "SAVEPOINT",
    "RELEASE SAVEPOINT",
    "ROLLBACK TO SAVEPOINT",
];

pub(in super::super) fn record(
    routines: &crate::migration::dynamic::Routines<'_>,
    body: (bool, bool),
    facts: &mut SqlSchemaFileFacts,
    positions: Option<&mut Positions>,
) -> PolicySpans {
    let spans = direct(routines.sql, body, facts, positions);
    // Dollar-quoted DO bodies are already peeled into AST metadata. Only the
    // new token facts need this projection; do not duplicate existing metadata.
    for body in &routines.peeled {
        let mut nested = SqlSchemaFileFacts::default();
        direct(
            &body.sql,
            (true, body.starts_in_declarations),
            &mut nested,
            None,
        );
        for mut kind in nested.statement_kinds {
            kind.line = body.source_line(kind.line);
            facts.statement_kinds.push(kind);
        }
        for mut used in nested.clause_uses {
            used.line = body.source_line(used.line);
            used.column = 1;
            facts.clause_uses.push(used);
        }
        for mut setting in nested.setting_uses {
            setting.line = body.source_line(setting.line);
            facts.setting_uses.push(setting);
        }
    }
    spans
}

fn direct(
    sql: &str,
    (procedural, mut declarations): (bool, bool),
    facts: &mut SqlSchemaFileFacts,
    mut positions: Option<&mut Positions>,
) -> PolicySpans {
    let mut spans = PolicySpans::default();
    let normalized = normalize_copy_data_for_tokens(sql);
    let tokens = tokenize_raw_unicode(&normalized);
    let atomic = tokens.iter().any(|t| word(t, "ATOMIC"));
    let track_rules = !atomic && positions.is_some() && tokens.iter().any(|t| word(t, "RULE"));
    let mut starts = Vec::new();
    for (ordinal, (outer, code)) in crate::parse::policy_chunks(&tokens, track_rules).enumerate() {
        if let Some(positions) = positions.as_deref_mut() {
            positions.record_raw(&code, ordinal, procedural);
        }
        if let Some(first) = code.first().filter(|_| outer) {
            let start = first.span.start;
            starts.push((start.line as usize, start.column as usize));
        }
        let start = statement_head::scan(&code, procedural, &mut declarations);
        let statement = start.map(|start| &code[start..]).unwrap_or_default();
        spans.record(statement, procedural);
        if let Some(kind) = new_kind(statement) {
            facts.statement_kinds.push(SqlStatementKind {
                kind: kind.into(),
                line: statement[0].span.start.line.max(1) as usize,
            });
        }
        facts.clause_uses.extend(extension_version(statement));
        settings::collect(statement, &code, &mut facts.setting_uses);
    }
    // Parser-backed atomic boundaries disambiguate CASE aliases from expressions.
    if atomic {
        starts = atomic::record(&tokens, procedural, &mut facts.statement_kinds);
    }
    if let Some(positions) = positions.filter(|_| atomic || track_rules) {
        positions.retain_top_level(&starts);
    }
    spans
}

fn extension_version(statement: &[&TokenWithSpan]) -> Option<SqlPolicyClauseUse> {
    let [first, second, ..] = statement else {
        return None;
    };
    if !word(first, "CREATE") || !word(second, "EXTENSION") {
        return None;
    }
    let tokens: Vec<_> = statement.iter().map(|token| &token.token).collect();
    crate::parse::extension_has_version(&tokens).then_some(SqlPolicyClauseUse {
        clause: SqlPolicyClause::CreateExtensionVersion,
        line: first.span.start.line.max(1) as usize,
        column: first.span.start.column.max(1) as usize,
    })
}
