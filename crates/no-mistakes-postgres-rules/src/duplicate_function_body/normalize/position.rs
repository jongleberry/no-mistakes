//! Where a word can only be a name, even when it is also a SQL keyword.

use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Word};

/// Keywords that PostgreSQL does not reserve and that commonly name columns.
/// A word that another identifier could replace with a different meaning, such
/// as a type, an interval unit or a `RAISE` option, stays out.
const COLUMN_WORDS: &[Keyword] = &[
    Keyword::ACTION,
    Keyword::CATEGORY,
    Keyword::CHANNEL,
    Keyword::CLASS,
    Keyword::COMMENT,
    Keyword::DATA,
    Keyword::ID,
    Keyword::KEY,
    Keyword::LEVEL,
    Keyword::LOCATION,
    Keyword::METADATA,
    Keyword::NAME,
    Keyword::OBJECT,
    Keyword::OPTIONS,
    Keyword::OWNER,
    Keyword::PASSWORD,
    Keyword::PATH,
    Keyword::PLAN,
    Keyword::POSITION,
    Keyword::RESULT,
    Keyword::SCOPE,
    Keyword::SIZE,
    Keyword::SOURCE,
    Keyword::STATUS,
    Keyword::TAG,
    Keyword::TARGET,
    Keyword::TYPE,
    Keyword::URL,
    Keyword::VALUE,
    Keyword::VERSION,
];

/// A qualified member, or a listed column word where it does not shape the
/// statement.
pub(super) fn named(tokens: &[Token], index: usize, word: &Word) -> bool {
    let previous = index.checked_sub(1).map(|prior| &tokens[prior]);
    matches!(previous, Some(Token::Period))
        || COLUMN_WORDS.contains(&word.keyword) && !structural(tokens, index, word.keyword)
}

/// `%TYPE`, `CREATE TYPE`, `PRIMARY KEY`, `FOR KEY SHARE` and
/// `MATCHED BY SOURCE`.
fn structural(tokens: &[Token], index: usize, keyword: Keyword) -> bool {
    let at = |back: usize| index.checked_sub(back).map(|prior| &tokens[prior]);
    let follows = |back: usize, expected: &[Keyword]| {
        at(back).is_some_and(|token| expected.iter().any(|key| is_keyword(token, *key)))
    };
    matches!(at(1), Some(Token::Mod))
        || follows(1, &[Keyword::CREATE, Keyword::ALTER, Keyword::DROP])
        || keyword == Keyword::KEY
            && follows(
                1,
                &[
                    Keyword::PRIMARY,
                    Keyword::FOREIGN,
                    Keyword::FOR,
                    Keyword::NO,
                ],
            )
        || follows(1, &[Keyword::BY]) && follows(2, &[Keyword::MATCHED])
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
