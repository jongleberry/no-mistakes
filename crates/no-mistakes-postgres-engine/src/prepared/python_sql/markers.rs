//! What Psycopg does to a query that has bind arguments, before the server sees it.

use super::super::literal_sql::LiteralSql;
use super::Driver;
use crate::sql_identifier_syntax::helper_recovery::sql_text::byte_offset;
use no_mistakes_postgres_sql::parse::source_comments::source_tokens_with_location;
use regex::Regex;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;
use std::sync::LazyLock;

/// Psycopg reads the whole text with one regular expression, quotes and comments
/// included, so the same is done here: `%`, an optional `(name)`, one character.
static MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"%(?:\(([^)]+)\))?([\s\S])?").expect("valid Psycopg marker regex")
});

/// Turn markers into PostgreSQL parameters and `%%` into `%`.
/// `None` when the driver would raise instead of sending the query.
pub(super) fn translate(sql: &mut LiteralSql, driver: Driver) -> Option<()> {
    let mut names: Vec<&str> = Vec::new();
    let mut positional = 0;
    let mut edits = Vec::new();
    for marker in MARKER.captures_iter(&sql.text) {
        let name = marker.get(1).map(|name| name.as_str());
        let replacement = match (name, marker.get(2)?.as_str()) {
            (None, "%") => "%".to_owned(),
            (name, format) => {
                let known =
                    format == "s" || driver == Driver::Psycopg && matches!(format, "b" | "t");
                if !known {
                    return None;
                }
                let number = match name {
                    None => {
                        positional += 1;
                        positional
                    }
                    // A name over two lines would move the lines behind it.
                    Some(name) if name.contains('\n') => return None,
                    Some(name) => {
                        names
                            .iter()
                            .position(|seen| *seen == name)
                            .unwrap_or_else(|| {
                                names.push(name);
                                names.len() - 1
                            })
                            + 1
                    }
                };
                format!("${number}")
            }
        };
        edits.push((marker.get(0)?.range(), replacement));
    }
    if positional > 0 && !names.is_empty() {
        return None;
    }
    sql.replace(&edits);
    if driver == Driver::Psycopg2 {
        parenthesize_in_parameters(sql);
    }
    Some(())
}

/// Psycopg 2 writes a tuple as `(1, 2)`, so `IN %s` is ordinary code there.
fn parenthesize_in_parameters(sql: &mut LiteralSql) {
    let mut tokens = source_tokens_with_location(&sql.text);
    tokens.retain(|token| !matches!(token.token, Token::Whitespace(_)));
    let edits: Vec<_> = tokens
        .windows(2)
        .filter_map(|pair| match (&pair[0].token, &pair[1].token) {
            (Token::Word(word), Token::Placeholder(parameter)) if word.keyword == Keyword::IN => {
                let at = pair[1].span.start;
                let start = byte_offset(&sql.text, at.line as u32, at.column as u32)?;
                Some((start..start + parameter.len(), format!("({parameter})")))
            }
            _ => None,
        })
        .collect();
    sql.replace(&edits);
}

#[cfg(test)]
mod tests;
