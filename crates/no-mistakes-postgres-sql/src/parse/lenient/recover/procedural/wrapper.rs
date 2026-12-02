use super::super::super::chunks::StatementBoundary;
use super::labels::{closing_name, split as split_label};
use super::{boundary, word};
use sqlparser::tokenizer::{Token, TokenWithSpan};

#[derive(PartialEq, Eq)]
enum Block {
    Begin(Option<String>, bool),
    If(bool),
    Loop(Option<String>),
    Case(bool),
}

pub(in super::super) fn complete(tokens: &[TokenWithSpan]) -> bool {
    let code: Vec<_> = tokens
        .iter()
        .map(|item| &item.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let mut pending = code.as_slice();
    let mut blocks = Vec::new();
    let mut began = false;
    let mut pending_declare = false;
    let mut pending_label = None;
    loop {
        let (opening, code) = split_label(pending);
        let [first, rest @ ..] = code else {
            break;
        };
        if matches!(first, Token::SemiColon) {
            return false;
        }
        if began && blocks.is_empty() {
            return false;
        }
        if word(first, "BEGIN") {
            if rest
                .first()
                .is_none_or(|token| matches!(token, Token::SemiColon))
            {
                return false;
            }
            let block_label = match (pending_label.take(), opening) {
                (Some(_), Some(_)) => return false,
                (declared, opened) => declared.or(opened),
            };
            began = true;
            pending_declare = false;
            blocks.push(Block::Begin(block_label, false));
            pending = rest;
        } else if word(first, "DECLARE") {
            let label = match (pending_label.take(), opening) {
                (Some(_), Some(_)) => return false,
                (declared, opened) => declared.or(opened),
            };
            pending_declare = true;
            pending_label = label;
            pending = if rest.first().is_some_and(|token| word(token, "BEGIN")) {
                rest
            } else {
                after_sql_statement(code)
            };
        } else if word(first, "END") {
            if pending_declare {
                return false;
            }
            let end = next_semicolon(rest);
            if blocks
                .pop()
                .zip(ending(&rest[..end]))
                .is_none_or(|(open, end)| !matches_end(open, end))
            {
                return false;
            }
            pending = rest.get(end + 1..).unwrap_or_default();
        } else if pending_declare || !began {
            if !pending_declare {
                return false;
            }
            pending = after_sql_statement(code);
        } else if word(first, "ELSE") {
            let Some(Block::If(has_else) | Block::Case(has_else)) = blocks.last_mut() else {
                return false;
            };
            if *has_else {
                return false;
            }
            *has_else = true;
            pending = rest;
        } else if word(first, "EXCEPTION") {
            let Some(Block::Begin(_, in_exception)) = blocks.last_mut() else {
                return false;
            };
            if *in_exception || !rest.first().is_some_and(|token| word(token, "WHEN")) {
                return false;
            }
            *in_exception = true;
            pending = rest;
        } else if word(first, "ELSIF") || word(first, "WHEN") {
            let valid_owner = if word(first, "ELSIF") {
                matches!(blocks.last(), Some(Block::If(false)))
            } else {
                matches!(
                    blocks.last(),
                    Some(Block::Case(false) | Block::Begin(_, true))
                )
            };
            let Some(at) = valid_owner
                .then(|| boundary(&code[..next_semicolon(code)], "THEN").filter(|&at| at > 1))
                .flatten()
            else {
                return false;
            };
            pending = &code[at + 1..];
        } else {
            pending = match after_control(code, opening, &mut blocks) {
                Some(Some(rest)) => rest,
                Some(None) => return false,
                None => after_sql_statement(code),
            };
        }
    }
    began && !pending_declare && blocks.is_empty()
}

fn next_semicolon(code: &[&Token]) -> usize {
    code.iter()
        .position(|token| **token == Token::SemiColon)
        .unwrap_or(code.len())
}

fn after_sql_statement<'a>(code: &'a [&'a Token]) -> &'a [&'a Token] {
    let mut boundary = StatementBoundary::default();
    code.iter()
        .position(|token| boundary.terminator(token))
        .map_or(&[], |at| &code[at + 1..])
}

fn ending(rest: &[&Token]) -> Option<Block> {
    match rest {
        [kind] if word(kind, "IF") => Some(Block::If(false)),
        [kind] if word(kind, "CASE") => Some(Block::Case(false)),
        [kind] if word(kind, "LOOP") => Some(Block::Loop(None)),
        [kind, name] if word(kind, "LOOP") => closing_name(name).map(|n| Block::Loop(Some(n))),
        [] => Some(Block::Begin(None, false)),
        [name] => closing_name(name).map(|n| Block::Begin(Some(n), false)),
        _ => None,
    }
}

fn matches_end(open: Block, end: Block) -> bool {
    match (open, end) {
        (Block::If(_), Block::If(_)) | (Block::Case(_), Block::Case(_)) => true,
        (Block::Begin(open, _), Block::Begin(end, _)) | (Block::Loop(open), Block::Loop(end)) => {
            end.is_none() || open == end
        }
        _ => false,
    }
}

fn after_control<'a>(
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
