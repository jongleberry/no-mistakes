use super::super::{boundary, word};
use super::{next_semicolon, Block};
use sqlparser::tokenizer::Token;

pub(super) fn after_branch<'a>(
    first: &Token,
    rest: &'a [&'a Token],
    code: &'a [&'a Token],
    blocks: &mut [Block],
) -> Option<Option<&'a [&'a Token]>> {
    if word(first, "ELSE") {
        let Some(Block::If(has_else) | Block::Case(has_else)) = blocks.last_mut() else {
            return Some(None);
        };
        if *has_else {
            return Some(None);
        }
        *has_else = true;
        return Some(Some(rest));
    }
    if word(first, "EXCEPTION") {
        let Some(Block::Begin(_, in_exception)) = blocks.last_mut() else {
            return Some(None);
        };
        if *in_exception || !rest.first().is_some_and(|token| word(token, "WHEN")) {
            return Some(None);
        }
        *in_exception = true;
        return Some(Some(rest));
    }
    if word(first, "ELSIF") || word(first, "WHEN") {
        let valid_owner = if word(first, "ELSIF") {
            matches!(blocks.last(), Some(Block::If(false)))
        } else {
            matches!(
                blocks.last(),
                Some(Block::Case(false) | Block::Begin(_, true))
            )
        };
        let next = valid_owner
            .then(|| boundary(&code[..next_semicolon(code)], "THEN").filter(|&at| at > 1))
            .flatten()
            .map(|at| &code[at + 1..]);
        return Some(next);
    }
    None
}

pub(super) fn after_control<'a>(
    code: &'a [&'a Token],
    opening: Option<String>,
    blocks: &mut Vec<Block>,
) -> Option<Option<&'a [&'a Token]>> {
    let [first, rest @ ..] = code else {
        return None;
    };
    let (marker, block) = if word(first, "IF") {
        ("THEN", Some(Block::If(false)))
    } else if word(first, "CASE") {
        let header = &code[..next_semicolon(code)];
        let next = boundary(header, "WHEN").and_then(|when| {
            boundary(&header[when..], "THEN")
                .filter(|&at| at > 1)
                .map(|then| {
                    blocks.push(Block::Case(false));
                    &code[when + then + 1..]
                })
        });
        return Some(next);
    } else if ["FOR", "FOREACH", "WHILE"]
        .iter()
        .any(|kind| word(first, kind))
    {
        ("LOOP", Some(Block::Loop(opening)))
    } else if word(first, "LOOP") {
        blocks.push(Block::Loop(opening));
        return Some(Some(rest));
    } else {
        return None;
    };
    let next = boundary(&code[..next_semicolon(code)], marker)
        .filter(|&at| !word(first, "IF") || at > 1)
        .map(|at| {
            blocks.extend(block);
            &code[at + 1..]
        });
    Some(next)
}
