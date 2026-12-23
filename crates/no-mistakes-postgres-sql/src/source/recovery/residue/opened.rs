//! Which blocks a failed statement had left open where the parser stopped.
//! When the text is unclear, nothing counts as open: an extra diagnostic is
//! better than a dropped statement.
use super::closers::{keyword, significant, Block};
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    If,
    /// A `CASE` statement, closed by `END CASE`.
    Case,
    /// A `CASE` expression, closed by `END`. It has no tail of its own.
    Expression,
    Begin,
}

/// How many blocks of each [`Block`] kind are still open.
pub(super) fn opened(parser: &Parser<'_>, start: usize) -> [usize; 3] {
    let tokens: Vec<Token> = significant(parser, start, parser.index())
        .into_iter()
        .map(|(_, token)| token)
        .collect();
    let holds_body = holds_body(&tokens);
    let mut stack: Vec<Open> = Vec::new();
    let mut at = 0;
    while let Some(token) = tokens.get(at) {
        let previous = at.checked_sub(1).map(|index| &tokens[index]);
        let next = tokens.get(at + 1);
        // `x.end` and `AS case` are names. `AS BEGIN` opens a body.
        let qualified = previous == Some(&Token::Period);
        let named = qualified || previous.map(keyword) == Some(Keyword::AS);
        // Whether a statement starts here.
        let leads = match previous {
            None | Some(Token::SemiColon) => true,
            Some(token) => match keyword(token) {
                Keyword::THEN | Keyword::ELSE => {
                    matches!(stack.last(), Some(Open::If | Open::Case))
                }
                Keyword::BEGIN => stack.last() == Some(&Open::Begin),
                _ => false,
            },
        };
        let opens = match keyword(token) {
            // A body starts with a statement; a column named `begin` does not.
            Keyword::BEGIN
                if !qualified && (leads || holds_body) && next.is_some_and(starts_statement) =>
            {
                Some(Open::Begin)
            }
            _ if named => None,
            Keyword::IF if leads => Some(Open::If),
            Keyword::CASE if leads => Some(Open::Case),
            Keyword::CASE => Some(Open::Expression),
            Keyword::END => {
                let closed = match next.map(keyword) {
                    Some(Keyword::IF) => Some(Open::If),
                    Some(Keyword::CASE) => Some(Open::Case),
                    _ => stack.last().copied().filter(|open| *open != Open::If),
                };
                // `END` without its opener on top: the text is not understood.
                if closed.is_none() || stack.pop() != closed {
                    return [0; 3];
                }
                // `END CASE` closes a `CASE` expression too, and its second word
                // opens nothing.
                at += usize::from(matches!(
                    next.map(keyword),
                    Some(Keyword::IF | Keyword::CASE)
                ));
                None
            }
            _ => None,
        };
        stack.extend(opens);
        at += 1;
    }
    let count = |open| stack.iter().filter(|entry| **entry == open).count();
    let mut blocks = [0; 3];
    blocks[Block::If as usize] = count(Open::If);
    blocks[Block::Case as usize] = count(Open::Case);
    blocks[Block::Begin as usize] = count(Open::Begin);
    blocks
}

/// Whether the statement is a routine, a trigger or a `WHILE`, the only ones
/// that hold a `BEGIN` body further on.
fn holds_body(tokens: &[Token]) -> bool {
    let mut words = tokens.iter().map(keyword);
    match words.next() {
        Some(Keyword::WHILE) => true,
        Some(Keyword::CREATE) => words
            .find(|word| {
                !matches!(
                    word,
                    Keyword::OR | Keyword::REPLACE | Keyword::ALTER | Keyword::CONSTRAINT
                )
            })
            .is_some_and(|word| {
                matches!(
                    word,
                    Keyword::FUNCTION | Keyword::PROCEDURE | Keyword::TRIGGER
                )
            }),
        _ => false,
    }
}

pub(super) fn starts_statement(token: &Token) -> bool {
    matches!(
        keyword(token),
        Keyword::SELECT
            | Keyword::INSERT
            | Keyword::UPDATE
            | Keyword::DELETE
            | Keyword::WITH
            | Keyword::IF
            | Keyword::CASE
            | Keyword::SET
            | Keyword::BEGIN
            | Keyword::DECLARE
            | Keyword::RETURN
    )
}
