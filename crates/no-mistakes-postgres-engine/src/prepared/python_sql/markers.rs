//! What Psycopg does to a query that has bind arguments, before the server sees it.

use super::super::literal_sql::LiteralSql;
use super::Driver;
use crate::sql_identifier_syntax::helper_recovery::sql_text::byte_offset;
use no_mistakes_postgres_sql::parse::source_comments::source_tokens_with_location;
use regex::Regex;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;
use std::sync::LazyLock;

/// Psycopg 3 matches a regular expression against the text, and Psycopg 2 scans it
/// in C and then formats it. Both search quotes and comments too, so one pattern
/// over the whole text serves both: `%`, an optional `(name)`, one character.
static MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"%(?:\(([^)]+)\))?([\s\S])?").expect("valid Psycopg marker regex")
});

/// Turn markers into PostgreSQL parameters and `%%` into `%`.
/// `None` when the driver would raise instead of sending the query, or when a `%(name)s` name spans lines.
pub(super) fn translate(sql: &mut LiteralSql, driver: Driver) -> Option<()> {
    sql.replace(&replacements(&sql.text, driver)?);
    if driver == Driver::Psycopg2 {
        sql.replace(&in_parameters(&sql.text));
    }
    Some(())
}

pub(super) fn replacements(
    text: &str,
    driver: Driver,
) -> Option<Vec<(std::ops::Range<usize>, String)>> {
    let mut names: Vec<(&str, &str)> = Vec::new();
    let mut positional = 0;
    let mut edits = Vec::new();
    for marker in MARKER.captures_iter(text) {
        let name = marker.get(1).map(|name| name.as_str());
        let format = marker.get(2).map(|format| format.as_str());
        // Psycopg 3's pattern stops at a line break, so it sends such a `%`, and
        // one at the end of the text, as it is. Psycopg 2 fails on both.
        if driver == Driver::Psycopg && name.is_none() && matches!(format, None | Some("\n")) {
            continue;
        }
        let replacement = match (name, format?) {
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
                    Some(name) => match names.iter().position(|(seen, _)| *seen == name) {
                        // Psycopg 3 refuses one name with two formats.
                        Some(index) if names[index].1 != format => return None,
                        Some(index) => index + 1,
                        None => {
                            names.push((name, format));
                            names.len()
                        }
                    },
                };
                format!("${number}")
            }
        };
        edits.push((marker.get(0)?.range(), replacement));
    }
    if positional > 0 && !names.is_empty() {
        return None;
    }
    Some(edits)
}

/// Psycopg 2 writes a tuple as `(1, 2)`, so `IN %s` is ordinary code there.
pub(super) fn in_parameters(text: &str) -> Vec<(std::ops::Range<usize>, String)> {
    let mut tokens = source_tokens_with_location(text);
    tokens.retain(|token| !matches!(token.token, Token::Whitespace(_)));
    tokens
        .windows(2)
        .filter_map(|pair| match (&pair[0].token, &pair[1].token) {
            (Token::Word(word), Token::Placeholder(parameter)) if word.keyword == Keyword::IN => {
                let at = pair[1].span.start;
                let start = byte_offset(text, at.line as u32, at.column as u32)?;
                let end = start + parameter.len();
                Some([(start..start, "(".to_owned()), (end..end, ")".to_owned())])
            }
            _ => None,
        })
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests;
