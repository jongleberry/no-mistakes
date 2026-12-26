//! Whether a query that was not read may write a column, judged by the start of
//! each statement in the text that is known.

use super::recovered_sql_may_write_columns;
use no_mistakes_postgres_sql::statement_start::is_marker;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan, Tokenizer};

/// True for `INSERT`, `UPDATE`, `MERGE`, for `WITH`, `EXPLAIN` and `PREPARE`
/// around one, and when a start is not known. This compatibility form assumes
/// that more text may follow.
pub fn column_write_may_start(known: &str) -> bool {
    column_write_may_start_open(known, true)
}

/// [`column_write_may_start`], with `open` saying whether more text may follow
/// what is known.
pub fn column_write_may_start_open(known: &str, open: bool) -> bool {
    let mut tokens = Vec::new();
    // An error later in the text keeps the tokens read before it.
    let _ =
        Tokenizer::new(&PostgreSqlDialect {}, known).tokenize_with_location_into_buf(&mut tokens);
    let tokens: Vec<&TokenWithSpan> = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    if tokens.is_empty() {
        return true;
    }
    let mut segments = tokens
        .split(|token| token.token == Token::SemiColon)
        .peekable();
    let mut may = false;
    while let Some(segment) = segments.next() {
        // An empty last segment is a statement that was not read at all only
        // when the text may continue there. An empty one before it is complete.
        if segment.is_empty() {
            may |= open && segments.peek().is_none();
            continue;
        }
        may |= statement_may_write(segment);
    }
    may
}

fn statement_may_write(tokens: &[&TokenWithSpan]) -> bool {
    let Some((first, rest)) = tokens.split_first() else {
        return false;
    };
    let word = match &first.token {
        Token::Placeholder(_) | Token::Char('\0') => return true,
        Token::Word(word) => word,
        _ => return false,
    };
    // The markers that stand for a value which was not read.
    if is_marker(&word.value) {
        return true;
    }
    match word.keyword {
        Keyword::INSERT | Keyword::UPDATE | Keyword::MERGE => true,
        Keyword::WITH => {
            let text: Vec<String> = tokens.iter().map(|t| t.token.to_string()).collect();
            recovered_sql_may_write_columns(Some(&text.join(" ")))
        }
        Keyword::EXPLAIN => inner_may_write(explained(rest)),
        // `PREPARE name (types) AS statement`
        Keyword::PREPARE => rest
            .iter()
            .position(|token| keyword(token) == Some(Keyword::AS))
            .is_none_or(|at| inner_may_write(&rest[at + 1..])),
        _ => false,
    }
}

/// The statement in an `EXPLAIN` or a `PREPARE`. The known text may end before it.
fn inner_may_write(tokens: &[&TokenWithSpan]) -> bool {
    tokens.is_empty() || statement_may_write(tokens)
}

/// The statement after `EXPLAIN` and its options.
fn explained<'a, 'b>(mut tokens: &'a [&'b TokenWithSpan]) -> &'a [&'b TokenWithSpan] {
    if tokens.first().is_some_and(|t| t.token == Token::LParen) {
        let end = tokens.iter().position(|t| t.token == Token::RParen);
        tokens = end.map_or(&[], |end| &tokens[end + 1..]);
    }
    while tokens.first().is_some_and(|t| {
        matches!(keyword(t), Some(Keyword::ANALYZE | Keyword::VERBOSE))
            || matches!(&t.token, Token::Word(word) if word.keyword == Keyword::NoKeyword && word.value.eq_ignore_ascii_case("ANALYSE"))
    }) {
        tokens = &tokens[1..];
    }
    tokens
}

fn keyword(token: &TokenWithSpan) -> Option<Keyword> {
    match &token.token {
        Token::Word(word) => Some(word.keyword),
        _ => None,
    }
}
