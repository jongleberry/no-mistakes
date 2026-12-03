use super::super::super::chunks::StatementBoundary;
use super::labels::{closing_name, split as split_label};
use super::{boundary, word};
use sqlparser::tokenizer::{Token, TokenWithSpan};

#[derive(PartialEq, Eq)]
enum Block {
    Begin(Option<String>),
    If,
    Loop(Option<String>),
    Case,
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
    let mut declaring = false;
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
            blocks.push(Block::Begin(block_label));
            pending = rest;
        } else if word(first, "DECLARE") {
            declaring = true;
            pending_label = opening;
            pending = if rest.first().is_some_and(|token| word(token, "BEGIN")) {
                rest
            } else {
                after_sql_statement(code)
            };
        } else if !began {
            if !declaring {
                return false;
            }
            pending = after_sql_statement(code);
        } else if word(first, "END") {
            let end = next_semicolon(rest);
            if blocks
                .pop()
                .zip(ending(&rest[..end]))
                .is_none_or(|(open, end)| !matches_end(open, end))
            {
                return false;
            }
            pending = rest.get(end + 1..).unwrap_or_default();
        } else if word(first, "ELSE") {
            if !matches!(blocks.last(), Some(Block::If | Block::Case)) {
                return false;
            }
            pending = rest;
        } else {
            pending = after_control(code, opening, &mut blocks)
                .unwrap_or_else(|| after_sql_statement(code));
        }
    }
    began && blocks.is_empty()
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
        [kind] if word(kind, "IF") => Some(Block::If),
        [kind] if word(kind, "CASE") => Some(Block::Case),
        [kind] if word(kind, "LOOP") => Some(Block::Loop(None)),
        [kind, name] if word(kind, "LOOP") => closing_name(name).map(|n| Block::Loop(Some(n))),
        [] => Some(Block::Begin(None)),
        [name] => closing_name(name).map(|n| Block::Begin(Some(n))),
        _ => None,
    }
}

fn matches_end(open: Block, end: Block) -> bool {
    match (open, end) {
        (Block::If, Block::If) | (Block::Case, Block::Case) => true,
        (Block::Begin(open), Block::Begin(end)) | (Block::Loop(open), Block::Loop(end)) => {
            end.is_none() || open == end
        }
        _ => false,
    }
}

fn after_control<'a>(
    code: &'a [&'a Token],
    opening: Option<String>,
    blocks: &mut Vec<Block>,
) -> Option<&'a [&'a Token]> {
    let [first, rest @ ..] = code else {
        return None;
    };
    let (marker, block) = if word(first, "IF") {
        ("THEN", Some(Block::If))
    } else if word(first, "CASE") {
        ("THEN", Some(Block::Case))
    } else if word(first, "ELSIF") || word(first, "WHEN") {
        ("THEN", None)
    } else if ["FOR", "FOREACH", "WHILE"]
        .iter()
        .any(|kind| word(first, kind))
    {
        ("LOOP", Some(Block::Loop(opening)))
    } else if word(first, "LOOP") {
        blocks.push(Block::Loop(opening));
        return Some(rest);
    } else if word(first, "EXCEPTION") {
        return Some(rest);
    } else {
        return None;
    };
    let at = boundary(&code[..next_semicolon(code)], marker)?;
    blocks.extend(block);
    Some(&code[at + 1..])
}
