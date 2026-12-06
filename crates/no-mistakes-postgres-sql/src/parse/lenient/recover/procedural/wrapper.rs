use super::super::super::chunks::StatementBoundary;
use super::labels::{closing_name, split as split_label};
use super::word;
use sqlparser::tokenizer::{Token, TokenWithSpan};

mod control;
use control::{after_branch, after_control};
pub(super) use control::{
    case_header, exception_conditions, sqlstate_keyword, string_literal_at, valid_sqlstate,
    when_condition,
};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Block {
    Begin(Option<String>, bool),
    If(bool),
    Loop(Option<String>),
    Case { has_else: bool, simple: bool },
}

pub(in super::super) fn complete(tokens: &[TokenWithSpan]) -> bool {
    complete_with_header_scans(tokens, || {})
}

pub(super) fn complete_with_header_scans(
    tokens: &[TokenWithSpan],
    mut header_scanned: impl FnMut(),
) -> bool {
    let code: Vec<_> = tokens
        .iter()
        .map(|item| &item.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let mut pending = code.as_slice();
    let mut semicolon_suffix = None;
    let mut blocks = Vec::new();
    let mut began = false;
    let mut pending_declare = false;
    let mut pending_label = None;
    loop {
        let (opening, code) = split_label(pending);
        let [first, rest @ ..] = code else {
            break;
        };
        if invalid_step(first, began, &blocks, pending_declare, opening.is_some()) {
            return false;
        }
        if word(first, "BEGIN") {
            if transaction_begin(rest)
                || rest
                    .first()
                    .is_none_or(|token| matches!(token, Token::SemiColon))
            {
                return false;
            }
            let block_label = pending_label.take().or(opening);
            began = true;
            pending_declare = false;
            blocks.push(Block::Begin(block_label, false));
            pending = rest;
        } else if word(first, "DECLARE") {
            let rest = after_declares(rest);
            if matches!(rest.first(), Some(Token::SemiColon) | None) {
                return false;
            }
            pending_label = pending_label.or(opening);
            pending_declare = true;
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
        } else if pending_declare {
            pending = after_sql_statement(code);
        } else if !began {
            return false;
        } else {
            let end = header_end(code, &mut semicolon_suffix, &mut header_scanned);
            let next = after_branch(first, rest, code, end, &mut blocks)
                .or_else(|| after_control(first, rest, code, end, opening, &mut blocks));
            let Some(next) = next.unwrap_or_else(|| {
                valid_loop_control(first, rest, &blocks).then(|| after_sql_statement(code))
            }) else {
                return false;
            };
            pending = next;
        }
    }
    began && !pending_declare && blocks.is_empty()
}

fn valid_loop_control(first: &Token, rest: &[&Token], blocks: &[Block]) -> bool {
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

pub(super) fn after_declares<'a>(mut rest: &'a [&'a Token]) -> &'a [&'a Token] {
    while rest.first().is_some_and(|token| word(token, "DECLARE")) {
        rest = &rest[1..];
    }
    rest
}

pub(super) fn transaction_begin(rest: &[&Token]) -> bool {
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

fn invalid_step(
    first: &Token,
    began: bool,
    blocks: &[Block],
    pending_declare: bool,
    has_opening: bool,
) -> bool {
    matches!(first, Token::SemiColon)
        || (began && blocks.is_empty())
        || (pending_declare && has_opening)
}

pub(super) fn merge_label(
    pending: Option<String>,
    opening: Option<String>,
) -> Option<Option<String>> {
    match (pending, opening) {
        (Some(_), Some(_)) => None,
        (declared, opened) => Some(declared.or(opened)),
    }
}

fn header_end(
    code: &[&Token],
    semicolon_suffix: &mut Option<usize>,
    header_scanned: &mut impl FnMut(),
) -> usize {
    let suffix = semicolon_suffix
        .filter(|&suffix| suffix < code.len())
        .unwrap_or_else(|| {
            header_scanned();
            code.len() - next_semicolon(code)
        });
    *semicolon_suffix = Some(suffix);
    code.len() - suffix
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

pub(super) fn single_token(tokens: Option<&[TokenWithSpan]>) -> bool {
    tokens.is_none_or(|tokens| {
        tokens
            .iter()
            .filter(|t| !matches!(t.token, Token::Whitespace(_) | Token::SemiColon))
            .count()
            <= 1
    })
}

pub(super) fn ending(rest: &[&Token]) -> Option<Block> {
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

pub(super) fn matches_end(open: Block, end: Block) -> bool {
    match (open, end) {
        (Block::If(_), Block::If(_)) | (Block::Case { .. }, Block::Case { .. }) => true,
        (Block::Begin(open, _), Block::Begin(end, _)) | (Block::Loop(open), Block::Loop(end)) => {
            end.is_none() || open == end
        }
        _ => false,
    }
}
