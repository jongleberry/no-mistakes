//! Narrow syntactic projections cover PostgreSQL utility grammar gaps without
//! pretending unsupported statements have an unrelated AST shape.
use crate::parse::{normalize_copy_data_for_tokens, unicode::tokenize_raw_unicode};
use crate::types::{SqlPolicyClause, SqlPolicyClauseUse, SqlSchemaFileFacts, SqlStatementKind};
use sqlparser::tokenizer::{Token, TokenWithSpan};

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
    sql: &str,
    body: (bool, bool),
    facts: &mut SqlSchemaFileFacts,
) -> PolicySpans {
    let spans = direct(sql, body, facts);
    // Dollar-quoted DO bodies are already peeled into AST metadata. Only the
    // new token facts need this projection; do not duplicate existing metadata.
    for body in super::super::dynamic::peeled_schema_bodies(sql) {
        let mut nested = SqlSchemaFileFacts::default();
        direct(&body.sql, (true, body.starts_in_declarations), &mut nested);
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
) -> PolicySpans {
    let mut spans = PolicySpans::default();
    let normalized = normalize_copy_data_for_tokens(sql);
    let tokens = tokenize_raw_unicode(&normalized);
    for code in significant_chunks(&tokens) {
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
    atomic::record(&tokens, procedural, &mut facts.statement_kinds);
    spans
}

fn significant_chunks(tokens: &[TokenWithSpan]) -> impl Iterator<Item = Vec<&TokenWithSpan>> {
    tokens
        .split(|token| matches!(token.token, Token::SemiColon))
        .map(|chunk| {
            chunk
                .iter()
                .filter(|token| !matches!(token.token, Token::Whitespace(_)))
                .collect()
        })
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
