//! Whether SQL that may not parse can hold an `EXPLAIN` that runs its statement.
//!
//! The unquoted word must be able to start a statement: the first token, or the
//! first one after a `;`. Comments, strings and names are not statements. The
//! body of a function is a string that only defines it. The body of a `DO` block
//! is a string that runs, so it is read.

mod block;
pub(crate) mod execution;

use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan, Tokenizer, Whitespace};

const WORD: &str = "explain";

/// For the SQL of one query. A plain `EXPLAIN` does not count: it runs nothing.
pub fn explain_may_execute(sql: &str) -> bool {
    judge(sql, false)
}

/// For a script, where a statement can also start on a new line: after a psql
/// command, or where a `;` is missing.
pub fn script_explain_may_execute(sql: &str) -> bool {
    judge(sql, true)
}

fn judge(sql: &str, lines: bool) -> bool {
    let mut tokens = Vec::new();
    match Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize_with_location_into_buf(&mut tokens) {
        Ok(()) => at_statement_start(&tokens, lines),
        Err(_) => unsplit_mentions(sql, &tokens),
    }
}

/// For text that cannot be split into tokens after `tokens`. Statements cannot
/// be told apart, so any mention outside a comment counts: in the tokens read, or
/// in the text after them.
fn unsplit_mentions(sql: &str, tokens: &[TokenWithSpan]) -> bool {
    tokens.iter().any(|token| match &token.token {
        Token::Whitespace(_) => false,
        other => mentions(&other.to_string()),
    }) || {
        let end = tokens.last().map(|token| token.span.end);
        let rest = end.map_or(sql, |end| after(sql, end));
        !rest.starts_with("/*") && mentions(rest)
    }
}

fn at_statement_start(tokens: &[TokenWithSpan], lines: bool) -> bool {
    let mut start = true;
    for (index, token) in tokens.iter().enumerate() {
        match &token.token {
            Token::Whitespace(Whitespace::Newline | Whitespace::SingleLineComment { .. }) => {
                start |= lines;
            }
            Token::Whitespace(_) => {}
            // psql ends a command with `\\`, and SQL can follow on the same line.
            Token::Backslash if lines && index > 0 => {
                start = tokens[index - 1].token == Token::Backslash;
            }
            Token::SemiColon => start = true,
            Token::Word(word) if start && word.quote_style.is_none() => {
                let rest = &tokens[index + 1..];
                let explained = || {
                    code(rest)
                        .take_while(|token| **token != Token::SemiColon)
                        .collect::<Vec<_>>()
                };
                if (word.keyword == Keyword::EXPLAIN && execution::may_execute(&explained()))
                    || (word.keyword == Keyword::DO && block::may_run_explain(rest))
                {
                    return true;
                }
                start = false;
            }
            _ => start = false,
        }
    }
    false
}

fn code(tokens: &[TokenWithSpan]) -> impl Iterator<Item = &Token> {
    tokens
        .iter()
        .map(|token| &token.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
}

/// The word itself, not a longer name that holds its letters.
fn mentions(text: &str) -> bool {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .any(|word| word.eq_ignore_ascii_case(WORD))
}

/// The text from a tokenizer location, whose line and column count characters.
fn after(sql: &str, at: Location) -> &str {
    let line = at.line.saturating_sub(1) as usize;
    let start: usize = sql.split_inclusive('\n').take(line).map(str::len).sum();
    let tail = &sql[start..];
    let column = at.column.saturating_sub(1) as usize;
    let offset = tail.char_indices().nth(column).map_or(tail.len(), |c| c.0);
    &tail[offset..]
}
