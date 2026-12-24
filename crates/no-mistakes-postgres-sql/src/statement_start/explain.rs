//! Whether SQL that may not parse can hold an `EXPLAIN` statement.
//!
//! The unquoted word must be able to start a statement: the first token, or the
//! first one after a `;`. Comments, strings and names are not statements, so
//! the body of a `DO` block or a function, which is a string, is not read.

use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan, Tokenizer, Whitespace};

const WORD: &str = "explain";

/// For the SQL of one query.
pub fn explain_may_start(sql: &str) -> bool {
    judge(sql, false)
}

/// For a script, where a statement can also start on a new line: after a psql
/// command, or where a `;` is missing.
pub fn script_explain_may_start(sql: &str) -> bool {
    judge(sql, true)
}

fn judge(sql: &str, lines: bool) -> bool {
    let mut tokens = Vec::new();
    match Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize_with_location_into_buf(&mut tokens) {
        Ok(()) => at_statement_start(&tokens, lines),
        // Statements cannot be told apart, so any mention outside a comment
        // counts: in the tokens read, or in the text after them.
        Err(_) => {
            tokens.iter().any(|token| match &token.token {
                Token::Whitespace(_) => false,
                other => mentions(&other.to_string()),
            }) || {
                let end = tokens.last().map(|token| token.span.end);
                let rest = end.map_or(sql, |end| after(sql, end));
                !rest.starts_with("/*") && mentions(rest)
            }
        }
    }
}

fn at_statement_start(tokens: &[TokenWithSpan], lines: bool) -> bool {
    let mut start = true;
    for token in tokens {
        match &token.token {
            Token::Whitespace(Whitespace::Newline | Whitespace::SingleLineComment { .. }) => {
                start |= lines;
            }
            Token::Whitespace(_) => {}
            Token::SemiColon => start = true,
            Token::Word(word)
                if start && word.quote_style.is_none() && word.keyword == Keyword::EXPLAIN =>
            {
                return true;
            }
            _ => start = false,
        }
    }
    false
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
