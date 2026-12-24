//! Whether text given to a library function is SQL or a label.

use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

/// Text written in the call that is a label, such as `nightly billing`.
pub(super) fn is_written_label(sql: &Expression<'_>) -> bool {
    let text = match unwrap_ts_wrappers(sql) {
        Expression::StringLiteral(literal) => literal.value.as_str(),
        Expression::TemplateLiteral(template) => template
            .quasis
            .first()
            .and_then(|quasi| quasi.value.raw.as_str().into()),
        _ => None,
    };
    text.is_some_and(|text| !can_start_statement(text))
}

/// The words a PostgreSQL statement can begin with.
const STATEMENT_STARTS: &[&str] = &[
    "ABORT",
    "ALTER",
    "ANALYSE",
    "ANALYZE",
    "BEGIN",
    "CALL",
    "CHECKPOINT",
    "CLOSE",
    "CLUSTER",
    "COMMENT",
    "COMMIT",
    "COPY",
    "CREATE",
    "DEALLOCATE",
    "DECLARE",
    "DELETE",
    "DISCARD",
    "DO",
    "DROP",
    "END",
    "EXECUTE",
    "EXPLAIN",
    "FETCH",
    "GRANT",
    "IMPORT",
    "INSERT",
    "LISTEN",
    "LOAD",
    "LOCK",
    "MERGE",
    "MOVE",
    "NOTIFY",
    "PREPARE",
    "REASSIGN",
    "REFRESH",
    "REINDEX",
    "RELEASE",
    "RESET",
    "REVOKE",
    "ROLLBACK",
    "SAVEPOINT",
    "SECURITY",
    "SELECT",
    "SET",
    "SHOW",
    "START",
    "TABLE",
    "TRUNCATE",
    "UNLISTEN",
    "UPDATE",
    "VACUUM",
    "VALUES",
    "WITH",
];

/// False only when the text opens with a word that starts no statement, as
/// `nightly billing` does. Comments and parentheses before it are skipped.
/// Text that opens otherwise, or cannot be split into words, may be SQL.
pub(super) fn can_start_statement(text: &str) -> bool {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, text).tokenize() else {
        return true;
    };
    let first = tokens
        .iter()
        .find(|token| !matches!(token, Token::Whitespace(_) | Token::LParen));
    match first {
        Some(Token::Word(word)) => {
            STATEMENT_STARTS.contains(&word.value.to_ascii_uppercase().as_str())
        }
        _ => true,
    }
}
