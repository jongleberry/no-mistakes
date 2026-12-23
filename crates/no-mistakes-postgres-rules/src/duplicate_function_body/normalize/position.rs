//! Where a word can only be a name, even when it is also a SQL keyword.

use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Word};

/// Keywords that PostgreSQL does not reserve, that commonly name columns, and
/// that do not shape a statement in a function body.
const COLUMN_WORDS: &[Keyword] = &[
    Keyword::ACTION,
    Keyword::NAME,
    Keyword::OWNER,
    Keyword::STATUS,
    Keyword::TYPE,
    Keyword::VALUE,
    Keyword::VERSION,
];

/// A qualified member, or a listed column word outside `%TYPE`.
pub(super) fn named(tokens: &[Token], index: usize, word: &Word) -> bool {
    let previous = index.checked_sub(1).map(|prior| &tokens[prior]);
    matches!(previous, Some(Token::Period))
        || COLUMN_WORDS.contains(&word.keyword) && !matches!(previous, Some(Token::Mod))
}

/// Part of the table path of `INSERT INTO t (cols)`, whose `(` is not a call.
pub(super) fn insert_target(tokens: &[Token], index: usize) -> bool {
    let mut start = index;
    while start >= 2 && matches!(tokens[start - 1], Token::Period) {
        start -= 2;
    }
    start >= 2 && is_keyword(&tokens[start - 1], Keyword::INTO) && {
        is_keyword(&tokens[start - 2], Keyword::INSERT)
    }
}

fn is_keyword(token: &Token, keyword: Keyword) -> bool {
    matches!(token, Token::Word(word) if word.quote_style.is_none() && word.keyword == keyword)
}
