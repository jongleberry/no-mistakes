//! Npgsql's named parameters, replaced by positional ones.
//!
//! Npgsql rewrites `@name` and `:name` to `$n` before it sends a statement, so
//! PostgreSQL never sees them. Without the same rewrite the parser reads
//! `@id` as the absolute value of a column called `id`.

use crate::parse::lex_postgres_tokens;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};
use std::collections::HashMap;

mod candidates;
use candidates::candidates;

/// SQL with its named parameters made positional.
#[derive(Debug, PartialEq, Eq)]
pub struct PositionalSql {
    pub sql: String,
    pub widened: Vec<Widening>,
}

/// A `$n` longer than the name it replaces. Columns count characters of the
/// original SQL, from 1.
#[derive(Debug, PartialEq, Eq)]
pub struct Widening {
    pub line: u64,
    pub column: u64,
    pub added: u32,
}

/// Returns `None` when the SQL stays as written: it has no named parameter, it
/// already has `$n` parameters (it is then treated as positional), or it cannot
/// be tokenized.
///
/// A `$n` shorter than its name is padded with spaces, so later columns stay.
#[must_use]
pub fn npgsql_positional_parameters(sql: &str) -> Option<PositionalSql> {
    let (tokens, error) = lex_postgres_tokens(sql);
    if error.is_some() || tokens.iter().any(is_positional) {
        return None;
    }
    let found = candidates(&tokens);
    if found.is_empty() {
        return None;
    }

    let mut numbers = HashMap::new();
    let mut output = String::with_capacity(sql.len());
    let mut widened = Vec::new();
    let mut chars = sql.char_indices();
    let mut at = Location { line: 1, column: 1 };
    let mut copied = 0;
    for parameter in found {
        let start = byte_offset(&mut chars, &mut at, parameter.start)?;
        let end = byte_offset(&mut chars, &mut at, parameter.end)?;
        // Names that differ only in case share one number.
        let next = numbers.len() + 1;
        let number = *numbers.entry(parameter.name.to_lowercase()).or_insert(next);
        let positional = format!("${number}");
        let width = sql[start..end].chars().count();
        output.push_str(&sql[copied..start]);
        output.push_str(&format!("{positional:<width$}"));
        if positional.len() > width {
            widened.push(Widening {
                line: parameter.start.line,
                column: parameter.start.column,
                added: (positional.len() - width) as u32,
            });
        }
        copied = end;
    }
    output.push_str(&sql[copied..]);
    Some(PositionalSql {
        sql: output,
        widened,
    })
}

fn is_positional(token: &TokenWithSpan) -> bool {
    matches!(&token.token, Token::Placeholder(text)
    if text.strip_prefix('$').is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    }))
}

/// Byte offset of a token location. Locations must be asked for in order.
fn byte_offset(
    chars: &mut std::str::CharIndices<'_>,
    at: &mut Location,
    target: Location,
) -> Option<usize> {
    loop {
        let offset = chars.offset();
        if *at == target {
            return Some(offset);
        }
        let (_, character) = chars.next()?;
        if character == '\n' {
            at.line += 1;
            at.column = 1;
        } else {
            at.column += 1;
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
