use super::{PlaceholderPositions, PreparedSql};
use crate::parse::last_statement_terminator;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Location, Tokenizer};

pub(super) fn last_terminator(
    sql: &str,
    prepared: &PreparedSql<'_>,
    positions: PlaceholderPositions<'_>,
) -> Option<Location> {
    if !sql.contains(';') {
        return None;
    }
    let before = first_unresolved_placeholder(sql, positions.unwrap_or_default());
    let tokens = prepared.tokens();
    if !tokens.is_empty() && prepared.tokens_preserve_source_positions() {
        return last_statement_terminator(tokens, before);
    }
    let mut prefix_tokens = Vec::new();
    // The tokenizer can retain complete leading statements after a lexical error.
    let _ = Tokenizer::new(&PostgreSqlDialect {}, prepared.normalized())
        .tokenize_with_location_into_buf(&mut prefix_tokens);
    last_statement_terminator(&prefix_tokens, before)
}

fn first_unresolved_placeholder(sql: &str, positions: &[(u32, u32)]) -> Option<Location> {
    let mut positions = positions.iter().copied().peekable();
    let mut line = 1;
    let mut column = 1;
    for (offset, character) in sql.char_indices() {
        positions.peek()?;
        if positions.next_if_eq(&(line, column)).is_some()
            && sql[offset..].starts_with("sql_placeholder_")
        {
            return Some(Location::from((u64::from(line), u64::from(column))));
        }
        if character == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    None
}
