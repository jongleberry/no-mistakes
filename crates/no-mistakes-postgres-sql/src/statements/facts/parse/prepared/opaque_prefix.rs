use super::{PlaceholderPositions, PreparedSql};
use crate::parse::{last_lexical_separator, last_statement_terminator, operator_boundary};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::Location;

pub(super) fn last_terminator(
    sql: &str,
    prepared: &PreparedSql<'_>,
    positions: PlaceholderPositions<'_>,
    boundary: Option<(u32, u32)>,
) -> Option<Location> {
    if !sql.contains(';') {
        return None;
    }
    let candidates = boundary
        .as_ref()
        .map_or(positions.unwrap_or_default(), std::slice::from_ref);
    let hole = first_unresolved_placeholder(sql, candidates);
    let before = hole.map(|(_, location)| location);
    let tokens = prepared.tokens();
    if !tokens.is_empty() && prepared.tokens_preserve_source_positions() {
        return last_statement_terminator(tokens, before);
    }
    let source_tokens = (!tokens.is_empty())
        .then(|| {
            operator_boundary::tokenize_with_location(&PostgreSqlDialect {}, prepared.normalized())
                .ok()
        })
        .flatten();
    if let Some(source_tokens) = source_tokens {
        return last_statement_terminator(&source_tokens, before);
    }
    // Match the lenient parser's lexical recovery when an aligned token stream is unavailable.
    let prefix = hole.map_or(sql, |(offset, _)| &sql[..offset]);
    let preceding = &prefix[..last_lexical_separator(prefix)?];
    let line = preceding.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = preceding.rsplit('\n').next()?.chars().count() + 1;
    Some(Location::from((line as u64, column as u64)))
}

fn first_unresolved_placeholder(sql: &str, positions: &[(u32, u32)]) -> Option<(usize, Location)> {
    let mut positions = positions.iter().copied().peekable();
    let mut line = 1;
    let mut column = 1;
    for (offset, character) in sql.char_indices() {
        positions.peek()?;
        if positions.next_if_eq(&(line, column)).is_some()
            && sql[offset..].starts_with("sql_placeholder_")
        {
            return Some((offset, Location::from((u64::from(line), u64::from(column)))));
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
