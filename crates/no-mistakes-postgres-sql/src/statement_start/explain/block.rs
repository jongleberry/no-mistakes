//! Whether the body of a `DO` block can run an `EXPLAIN`.
//!
//! The block runs its body, so an `EXPLAIN` in it is not a mere string. It can be
//! a statement of the body, or a string that the body executes. Which strings are
//! executed is not traced: one that reads like an `EXPLAIN` statement counts, and
//! prose such as `'explain the seed'` does not. A plan that runs nothing, such as
//! `EXPLAIN (FORMAT JSON) SELECT 1`, does not count either.

use super::execution::{is_marker, is_statement, may_execute};
use super::{code, unsplit_mentions};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan, Tokenizer};

/// `rest` holds the tokens after `DO`.
pub(super) fn may_run_explain(rest: &[TokenWithSpan]) -> bool {
    let mut code = code(rest);
    let mut next = code.next();
    if matches!(next, Some(Token::Word(word)) if word.keyword == Keyword::LANGUAGE) {
        next = code.nth(1);
    }
    let Some(body) = next.and_then(string) else {
        return false;
    };
    let mut tokens = Vec::new();
    match Tokenizer::new(&PostgreSqlDialect {}, body).tokenize_with_location_into_buf(&mut tokens) {
        Ok(()) => body_runs_explain(&tokens),
        Err(_) => unsplit_mentions(body, &tokens),
    }
}

fn body_runs_explain(tokens: &[TokenWithSpan]) -> bool {
    let mut start = true;
    let mut message = false;
    let tokens: Vec<&Token> = code(tokens).collect();
    let executes = tokens
        .iter()
        .any(|token| matches!(token, Token::Word(word) if word.keyword == Keyword::EXECUTE));
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::SemiColon => {
                start = true;
                message = false;
            }
            Token::Word(word) if word.quote_style.is_none() => {
                if start && word.keyword == Keyword::EXPLAIN && runs(&tokens[index + 1..]) {
                    return true;
                }
                let is = |name: &&str| word.value.eq_ignore_ascii_case(name);
                start = ["BEGIN", "THEN", "ELSE", "LOOP", "IN", "FOR"]
                    .iter()
                    .any(is);
                message |= is(&"RAISE");
            }
            token => {
                let rest = &tokens[index + 1..];
                if !message
                    && string(token).is_some_and(|text| is_explain_text(text, executes, rest))
                {
                    return true;
                }
                start = false;
            }
        }
    }
    false
}

/// Whether a statement in `text` is an `EXPLAIN`, or the start of one that the
/// body completes, such as `'EXPLAIN ' || query`. The word alone is a piece of one
/// when the body `executes` a string, however the pieces are joined. `rest` follows
/// the string.
fn is_explain_text(text: &str, executes: bool, rest: &[&Token]) -> bool {
    let spaced = |text: &str| text.starts_with(char::is_whitespace);
    let completed = executes
        || text.ends_with(char::is_whitespace)
        || match rest {
            [Token::StringConcat, ..] => true,
            // `run('EXPLAIN', ' ANALYZE …')`, not a list of values.
            [Token::Comma, next, ..] => string(next).is_some_and(spaced),
            _ => false,
        };
    let mut tokens = Vec::new();
    // An error later in the text keeps the tokens read before it.
    let _ =
        Tokenizer::new(&PostgreSqlDialect {}, text).tokenize_with_location_into_buf(&mut tokens);
    let tokens: Vec<&Token> = code(&tokens).collect();
    tokens
        .split(|token| **token == Token::SemiColon)
        .any(|statement| match statement {
            [Token::Word(word)] => word.keyword == Keyword::EXPLAIN && completed,
            [Token::Word(word), rest @ ..] => word.keyword == Keyword::EXPLAIN && runs(rest),
            _ => false,
        })
}

/// Whether `rest` continues an `EXPLAIN` that may run its statement.
fn runs(rest: &[&Token]) -> bool {
    let continues = match rest.first() {
        Some(Token::Word(word)) => {
            is_statement(rest[0])
                || matches!(word.keyword, Keyword::ANALYZE | Keyword::VERBOSE)
                || word.value.eq_ignore_ascii_case("ANALYSE")
                || is_marker(&word.value)
        }
        // Options, a `format` hole, or a value that was not read.
        Some(Token::LParen | Token::Mod | Token::Placeholder(_) | Token::Char('\0')) => true,
        _ => false,
    };
    continues && may_execute(rest)
}

fn string(token: &Token) -> Option<&str> {
    match token {
        Token::SingleQuotedString(text)
        | Token::EscapedStringLiteral(text)
        | Token::UnicodeStringLiteral(text) => Some(text),
        Token::DollarQuotedString(text) => Some(&text.value),
        _ => None,
    }
}
