use super::SqlRelationPredicateFact;
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Gives the relations of each `UPDATE` and `DELETE` in `statement` the names
/// the whole statement uses, `WITH` items and subqueries included.
pub(super) fn record<'a>(
    statement: &Statement,
    groups: impl Iterator<Item = &'a mut Vec<SqlRelationPredicateFact>>,
) {
    let mut groups = groups.peekable();
    if groups.peek().is_none() {
        return;
    }
    let names = Arc::new(names(statement));
    for relation in groups.flatten() {
        if let Some((_, used)) = &mut relation.write {
            *used = names.clone();
        }
    }
}

// Words of the printed statement, so string literals and comments do not count.
fn names(statement: &Statement) -> BTreeSet<String> {
    let text = statement.to_string();
    let mut tokens = Vec::new();
    // The text is the parser's own output; an error keeps the words before it.
    let _ =
        Tokenizer::new(&PostgreSqlDialect {}, &text).tokenize_with_location_into_buf(&mut tokens);
    tokens
        .into_iter()
        .filter_map(|token| match token.token {
            Token::Word(word) if word.quote_style.is_some() => Some(word.value),
            Token::Word(word) => Some(word.value.to_ascii_lowercase()),
            _ => None,
        })
        .collect()
}
