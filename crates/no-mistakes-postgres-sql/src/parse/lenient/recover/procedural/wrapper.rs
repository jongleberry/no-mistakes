use super::super::super::chunks::StatementBoundary;
use super::{boundary, label, unlabeled, word};
use sqlparser::tokenizer::{Token, TokenWithSpan};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    Begin,
    If,
    Loop,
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
    loop {
        let code = unlabeled(pending);
        let [first, rest @ ..] = code else {
            break;
        };
        if matches!(first, Token::SemiColon) {
            pending = rest;
            continue;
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
            began = true;
            blocks.push(Block::Begin);
            pending = rest;
        } else if word(first, "DECLARE") {
            declaring = true;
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
                .is_none_or(|(open, end)| open != end)
            {
                return false;
            }
            pending = rest.get(end + 1..).unwrap_or_default();
        } else {
            pending = after_control(code, &mut blocks).unwrap_or_else(|| after_sql_statement(code));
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
        [kind] if word(kind, "LOOP") => Some(Block::Loop),
        [kind, name] if word(kind, "LOOP") && label(name) => Some(Block::Loop),
        [] => Some(Block::Begin),
        [name] if label(name) => Some(Block::Begin),
        _ => None,
    }
}

fn after_control<'a>(code: &'a [&'a Token], blocks: &mut Vec<Block>) -> Option<&'a [&'a Token]> {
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
        ("LOOP", Some(Block::Loop))
    } else if word(first, "LOOP") {
        blocks.push(Block::Loop);
        return Some(rest);
    } else if word(first, "ELSE") || word(first, "EXCEPTION") {
        return Some(rest);
    } else {
        return None;
    };
    let at = boundary(&code[..next_semicolon(code)], marker)?;
    blocks.extend(block);
    Some(&code[at + 1..])
}
