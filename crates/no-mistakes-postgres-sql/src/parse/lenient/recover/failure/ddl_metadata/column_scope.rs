//! The tables whose columns a statement without an AST can change.
use super::{alter_target, matches_grammar, regress_alter, strip_tokens, Cursor};
use crate::types::SqlUnreadColumnScope;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::TokenWithSpan;

/// First words of `ALTER TABLE` actions that reach only the named table and its
/// descendants. Others, such as `SPLIT PARTITION`, can replace further tables.
const OWN_TABLE_ACTIONS: [&str; 6] = ["ADD", "ALTER", "CLUSTER", "DROP", "RESET", "SET"];

pub(in super::super) fn column_scope(tokens: &[TokenWithSpan]) -> SqlUnreadColumnScope {
    let code = strip_tokens(tokens);
    if matches_grammar(&code, regress_alter::storage::parse_column_storage)
        || matches_grammar(&code, regress_alter::storage::parse_sequence_values)
    {
        return SqlUnreadColumnScope::Nothing;
    }
    let mut cursor = Cursor(Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code));
    // PostgreSQL rejects a table as the object of these commands.
    if ["SEQUENCE", "TYPE", "DOMAIN"]
        .iter()
        .any(|object| cursor.words(&["ALTER", object]))
    {
        return SqlUnreadColumnScope::NoTable;
    }
    match alter_target(&mut cursor, "TABLE") {
        Some((schema, name)) if OWN_TABLE_ACTIONS.iter().any(|word| cursor.word(word)) => {
            SqlUnreadColumnScope::Table(schema, name)
        }
        _ => SqlUnreadColumnScope::AnyTable,
    }
}
