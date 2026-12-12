use super::super::labels::closing_name;
use super::super::word;
use super::Block;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn valid_loop_control(first: &Token, rest: &[&Token], blocks: &[Block]) -> bool {
    let exit = word(first, "EXIT");
    if (!exit && !word(first, "CONTINUE"))
        || matches!(
            rest.first(),
            Some(Token::Assignment | Token::Eq | Token::Period | Token::LBracket)
        )
    {
        return true;
    }
    let label = rest
        .first()
        .filter(|token| !word(token, "WHEN"))
        .and_then(|token| closing_name(token));
    match label {
        Some(label) => blocks
            .iter()
            .rev()
            .find_map(|block| match block {
                Block::Loop(Some(name)) if *name == label => Some(true),
                Block::Begin(Some(name), _) if *name == label => Some(exit),
                _ => None,
            })
            .unwrap_or(false),
        None => blocks.iter().any(|block| matches!(block, Block::Loop(_))),
    }
}

pub(in super::super) fn after_declares<'a>(mut rest: &'a [&'a Token]) -> &'a [&'a Token] {
    while rest.first().is_some_and(|token| word(token, "DECLARE")) {
        rest = &rest[1..];
    }
    rest
}

pub(in super::super) fn transaction_begin(rest: &[&Token]) -> bool {
    let Some(first) = rest.first() else {
        return false;
    };
    let next = rest.get(1);
    (word(first, "TRANSACTION") || word(first, "WORK"))
        && !matches!(
            next,
            Some(Token::Assignment | Token::Eq | Token::Period | Token::LBracket)
        )
        || word(first, "DEFERRABLE") && next.is_none_or(|token| **token == Token::SemiColon)
        || (word(first, "READ")
            && next.is_some_and(|token| word(token, "ONLY") || word(token, "WRITE")))
        || (word(first, "ISOLATION") && next.is_some_and(|token| word(token, "LEVEL")))
        || (word(first, "NOT") && next.is_some_and(|token| word(token, "DEFERRABLE")))
}

pub(in super::super) fn ending(rest: &[&Token]) -> Option<Block> {
    match rest {
        [kind] if word(kind, "IF") => Some(Block::If(false)),
        [kind] if word(kind, "CASE") => Some(Block::Case {
            has_else: false,
            simple: false,
        }),
        [kind] if word(kind, "LOOP") => Some(Block::Loop(None)),
        [kind, name] if word(kind, "LOOP") => closing_name(name).map(|n| Block::Loop(Some(n))),
        [] => Some(Block::Begin(None, false)),
        [name] => closing_name(name).map(|n| Block::Begin(Some(n), false)),
        _ => None,
    }
}

pub(in super::super) fn matches_end(open: Block, end: Block) -> bool {
    match (open, end) {
        (Block::If(_), Block::If(_)) | (Block::Case { .. }, Block::Case { .. }) => true,
        (Block::Begin(open, _), Block::Begin(end, _)) | (Block::Loop(open), Block::Loop(end)) => {
            end.is_none() || open == end
        }
        _ => false,
    }
}

pub(in super::super) fn single_token(tokens: Option<&[TokenWithSpan]>) -> bool {
    tokens.is_none_or(|tokens| {
        tokens
            .iter()
            .filter(|t| !matches!(t.token, Token::Whitespace(_) | Token::SemiColon))
            .count()
            <= 1
    })
}
