use super::super::super::chunks::StatementBoundary;
use super::labels::split as split_label;
use super::word;
use sqlparser::tokenizer::Token;

mod blocks;
use blocks::valid_loop_control;
pub(super) use blocks::{after_declares, ending, matches_end, single_token, transaction_begin};
mod control;
use control::{after_branch, after_control};
pub(super) use control::{
    case_header, exception_conditions, sqlstate_keyword, string_literal_at, valid_sqlstate,
    when_condition,
};
use std::ops::Range;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Block {
    Begin(Option<String>, bool),
    If(bool),
    Loop(Option<String>),
    Case { has_else: bool, simple: bool },
}

pub(super) enum Part {
    Declaration,
    Condition { project: bool },
    Case { when: usize },
    CaseArm,
    Loop,
    Action,
}

/// Walk the supported block grammar and emit each declaration, header, or
/// executable action with its range in the original token sequence.
pub(super) fn walk(
    code: &[&Token],
    mut header_scanned: impl FnMut(),
    mut visit: impl FnMut(Part, Range<usize>),
) -> bool {
    let mut emit = |part, suffix: &[&Token], len| {
        let start = code.len() - suffix.len();
        visit(part, start..start + len);
    };
    let mut pending = code;
    let mut semicolon_suffix = None;
    let mut blocks = Vec::new();
    let mut began = false;
    let mut loop_in_chunk = false;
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
                let len = statement_len(rest);
                emit(Part::Declaration, rest, len);
                after_statement(rest, len)
            };
            loop_in_chunk = false;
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
            pending = after_statement(rest, end);
            loop_in_chunk = false;
        } else if pending_declare {
            let len = statement_len(code);
            emit(Part::Declaration, code, len);
            pending = after_statement(code, len);
        } else if !began {
            return false;
        } else {
            let end = header_end(code, &mut semicolon_suffix, &mut header_scanned);
            let next = after_branch(first, rest, &code[..end], &mut blocks)
                .or_else(|| after_control(first, &code[..end], opening.clone(), &mut blocks));
            match next {
                Some(Some((used, part)))
                    if opening.is_none() || matches!(part, Some(Part::Loop)) =>
                {
                    if let Some(part) = part {
                        let part = match part {
                            Part::Condition { .. } => Part::Condition {
                                project: loop_in_chunk,
                            },
                            Part::Loop => {
                                loop_in_chunk = true;
                                Part::Loop
                            }
                            part => part,
                        };
                        emit(part, code, used);
                    }
                    pending = &code[used..];
                }
                Some(_) => return false,
                None if opening.is_none() && valid_loop_control(first, rest, &blocks) => {
                    let len = statement_len(code);
                    emit(Part::Action, code, len);
                    pending = after_statement(code, len);
                    loop_in_chunk = false;
                }
                None => return false,
            }
        }
    }
    pending.is_empty() && began && !pending_declare && blocks.is_empty()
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

fn statement_len(code: &[&Token]) -> usize {
    let mut boundary = StatementBoundary::default();
    code.iter()
        .position(|token| boundary.terminator(token))
        .unwrap_or(code.len())
}

fn after_statement<'a>(code: &'a [&'a Token], len: usize) -> &'a [&'a Token] {
    code.get(len + 1..).unwrap_or_default()
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
pub(super) mod test_helpers;
