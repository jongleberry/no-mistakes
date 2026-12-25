//! Whether an `EXPLAIN` may run the statement it explains.

use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;

/// `rest` holds the tokens after the word. Only known options without `ANALYZE`,
/// or a statement right after the word, show that nothing runs. A statement that
/// follows such options may be unknown: it cannot add an option.
pub(super) fn may_execute(rest: &[&Token]) -> bool {
    match rest {
        [Token::LParen, inner @ ..] => {
            !matches!(inner.first(), Some(Token::LParen))
                && !inner.first().is_some_and(|token| is_query(token))
                && options_may_execute(inner)
        }
        [Token::Word(word), next, ..] if word.keyword == Keyword::VERBOSE => !is_statement(next),
        [next, ..] => !is_statement(next),
        [] => true,
    }
}

/// `options` starts after the `(`. Options that do not end are not all known.
fn options_may_execute(options: &[&Token]) -> bool {
    let Some(end) = options.iter().position(|token| **token == Token::RParen) else {
        return true;
    };
    options[..end]
        .split(|token| **token == Token::Comma)
        .any(|option| match option {
            [Token::Word(name)] => is_analyze(&name.value) || is_marker(&name.value),
            [Token::Word(name), value] => {
                is_marker(&name.value) || value_may_enable(is_analyze(&name.value), value)
            }
            _ => true,
        })
}

fn value_may_enable(analyze: bool, value: &Token) -> bool {
    let text = match value {
        Token::Word(word) if !is_marker(&word.value) => &word.value,
        Token::SingleQuotedString(text) | Token::Number(text, _) => text,
        _ => return true,
    };
    analyze
        && !["false", "off", "0"]
            .iter()
            .any(|off| text.eq_ignore_ascii_case(off))
}

fn is_analyze(word: &str) -> bool {
    word.eq_ignore_ascii_case("ANALYZE") || word.eq_ignore_ascii_case("ANALYSE")
}

/// A name that stands for a value which was not read.
pub(super) fn is_marker(word: &str) -> bool {
    word.starts_with("sql_placeholder_") || word.starts_with(['\u{10FFFE}', '\u{10FFFF}'])
}

fn is_query(token: &Token) -> bool {
    matches!(token, Token::Word(word) if matches!(
        word.keyword,
        Keyword::SELECT | Keyword::WITH | Keyword::VALUES | Keyword::TABLE
    ))
}

/// Whether `token` starts a statement that `EXPLAIN` accepts.
pub(super) fn is_statement(token: &Token) -> bool {
    is_query(token)
        || matches!(token, Token::Word(word) if matches!(
            word.keyword,
            Keyword::INSERT
                | Keyword::UPDATE
                | Keyword::DELETE
                | Keyword::MERGE
                | Keyword::EXECUTE
                | Keyword::DECLARE
                | Keyword::CREATE
                | Keyword::REFRESH
        ))
}
