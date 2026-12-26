//! Whether text could be the start of a PostgreSQL statement.

mod explain;

pub use explain::{explain_may_execute, script_explain_may_execute};

pub use explain::execution::is_marker;

use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};

/// Judge by the first token after whitespace and comments. A statement starts
/// with an unquoted word, `(` or an empty `;`. Text with no readable first
/// token, or starting with a bind or an internal marker, is not judged and counts as a possible start.
pub fn can_start_statement(sql: &str) -> bool {
    let mut tokens = Vec::new();
    // An error later in the text keeps the tokens read before it.
    let _ = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize_with_location_into_buf(&mut tokens);
    tokens
        .iter()
        .map(|token| &token.token)
        .find(|token| {
            !matches!(
                token,
                Token::Whitespace(
                    Whitespace::Space
                        | Whitespace::Newline
                        | Whitespace::Tab
                        | Whitespace::SingleLineComment { .. }
                        | Whitespace::MultiLineComment(_)
                )
            )
        })
        .is_none_or(|token| match token {
            Token::Word(word) => word.quote_style.is_none(),
            Token::LParen | Token::SemiColon | Token::Placeholder(_) | Token::EOF => true,
            // A constant that was never filled in. The `U+10FFFF` and `U+10FFFE`
            // markers tokenize as unquoted words, so the word arm covers them.
            Token::Char('\0') => true,
            _ => false,
        })
}
