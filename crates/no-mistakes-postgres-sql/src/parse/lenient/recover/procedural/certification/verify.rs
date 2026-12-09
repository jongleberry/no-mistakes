use super::super::super::LocatedStatement;
use crate::fx::FxHashSet;
use sqlparser::tokenizer::{Token, TokenWithSpan};

use super::super::word;

mod parse;
use parse::{omitted_query_safety, parsed_located_statement, parsed_perform, query_end};

pub(super) fn omitted_queries_status(
    tokens: &[TokenWithSpan],
    produced: &[LocatedStatement],
    recovered_sites: &FxHashSet<(usize, usize)>,
) -> (bool, bool) {
    let complete_chunks: Vec<_> = produced
        .iter()
        .filter(|i| !i.function_projection && i.recovery_failure.is_none() && i.complete)
        .filter_map(|item| chunk_bounds(item.chunk_tokens.as_deref()?))
        .collect();
    let (mut safe, mut has_set_config) = (true, false);
    let mut state = super::super::BodyState::default();
    for chunk in super::super::super::super::chunks::located_chunks(tokens) {
        let was_declarations = state.declarations;
        state.control_chunk(chunk);
        if chunk_bounds(chunk).is_some_and(|bounds| complete_chunks.contains(&bounds)) {
            continue;
        }
        let code: Vec<_> = chunk
            .iter()
            .filter(|item| !matches!(item.token, Token::Whitespace(_)))
            .collect();
        let Some(offset) = declaration_name_offset(&code, was_declarations) else {
            safe = false;
            continue;
        };
        let (chunk_safe, chunk_set_config) = scan_chunk(&code[offset..], recovered_sites);
        safe &= chunk_safe;
        has_set_config |= chunk_set_config;
    }
    (safe, has_set_config)
}

fn declaration_name_offset(code: &[&TokenWithSpan], was_declarations: bool) -> Option<usize> {
    let bare: Vec<_> = code.iter().map(|item| &item.token).collect();
    let unlabeled = super::super::labels::unlabeled(&bare);
    let label_len = bare.len() - unlabeled.len();
    let Some(first) = unlabeled.first() else {
        return Some(bare.len());
    };
    if word(first, "DECLARE") {
        let tail = super::super::wrapper::after_declares(&unlabeled[1..]);
        let declare_count = unlabeled.len() - tail.len();
        if tail.is_empty() || tail.first().is_some_and(|t| word(t, "BEGIN")) {
            return Some(label_len);
        }
        return super::super::declaration::matches(tail).then_some(label_len + declare_count + 1);
    }
    if was_declarations && !word(first, "BEGIN") && !word(first, "END") {
        return super::super::declaration::matches(unlabeled).then_some(label_len + 1);
    }
    Some(label_len)
}

fn chunk_bounds(tokens: &[TokenWithSpan]) -> Option<((u64, u64), (u64, u64))> {
    let mut non_ws = tokens
        .iter()
        .filter(|item| !matches!(item.token, Token::Whitespace(_)));
    let first = non_ws.next()?.span.start;
    let last = non_ws.next_back().map_or(first, |item| item.span.end);
    Some(((first.line, first.column), (last.line, last.column)))
}

fn loop_query_flags(code: &[&TokenWithSpan]) -> Vec<bool> {
    let mut flags = vec![false; code.len()];
    let mut states: Vec<Option<bool>> = vec![None];
    let mut depth = 0;
    for (idx, item) in code.iter().enumerate() {
        flags[idx] = states.get(depth).copied().flatten().unwrap_or(false);
        match &item.token {
            Token::LParen => {
                depth += 1;
                if states.len() <= depth {
                    states.push(None);
                } else {
                    states[depth] = None;
                }
            }
            Token::RParen => depth = depth.saturating_sub(1),
            token if word(token, "IN") => states[depth] = Some(for_header(code, idx)),
            token if word(token, "LOOP") => states[depth] = Some(false),
            _ => {}
        }
    }
    flags
}

fn for_header(code: &[&TokenWithSpan], in_idx: usize) -> bool {
    let mut idx = in_idx;
    while idx > 0 {
        idx -= 1;
        let token = &code[idx].token;
        if word(token, "FOR") || word(token, "FOREACH") {
            return header_start(code, idx);
        }
        match token {
            Token::Word(_) if !word(token, "IN") => {}
            Token::Comma | Token::Period => {}
            _ => return false,
        }
    }
    false
}

fn header_start(code: &[&TokenWithSpan], for_idx: usize) -> bool {
    let mut boundary_idx = for_idx;
    if for_idx >= 3
        && matches!(&code[for_idx - 1].token, Token::ShiftRight)
        && matches!(&code[for_idx - 2].token, Token::Word(name) if crate::source::plpgsql_label_word(name))
        && matches!(&code[for_idx - 3].token, Token::ShiftLeft)
    {
        boundary_idx = for_idx - 3;
    }
    if boundary_idx == 0 {
        return true;
    }
    let prev = &code[boundary_idx - 1].token;
    matches!(prev, Token::SemiColon)
        || ["THEN", "ELSE", "LOOP", "BEGIN"]
            .iter()
            .any(|name| word(prev, name))
}

fn scan_chunk(
    code: &[&TokenWithSpan],
    recovered_sites: &FxHashSet<(usize, usize)>,
) -> (bool, bool) {
    let loop_flags = loop_query_flags(code);
    let (mut safe, mut has_set_config) = (true, false);
    let mut at = 0;
    while at < code.len() {
        let prev = at.checked_sub(1).map(|idx| &code[idx].token);
        let next = code.get(at + 1).map(|item| &item.token);
        let token = &code[at].token;
        if is_field_or_assign(prev, next) {
            at += 1;
            continue;
        }
        if is_opaque_sql_keyword(token, next) {
            safe = false;
            at += 1;
            continue;
        }
        let is_perform = word(token, "PERFORM");
        let is_query = [
            "SELECT", "WITH", "VALUES", "INSERT", "UPDATE", "DELETE", "MERGE",
        ]
        .iter()
        .any(|name| word(token, name));
        if !is_perform && !is_query {
            at += 1;
            continue;
        }
        let end = at + query_end(&code[at..], loop_flags[at]);
        let parsed = if is_perform {
            parsed_perform(&code[at + 1..end])
        } else {
            parsed_located_statement(&code[at..end])
        };
        let (query_safe, query_set_config) = parsed.map_or((false, false), |statement| {
            omitted_query_safety(statement, recovered_sites)
        });
        safe &= query_safe;
        has_set_config |= query_set_config;
        at = end;
    }
    (safe, has_set_config)
}

fn is_field_or_assign(prev: Option<&Token>, next: Option<&Token>) -> bool {
    matches!(prev, Some(Token::Period))
        || matches!(
            next,
            Some(Token::Assignment | Token::Eq | Token::Period | Token::LBracket)
        )
        || matches!(prev, Some(Token::ShiftLeft)) && matches!(next, Some(Token::ShiftRight))
        || prev.is_some_and(|token| word(token, "END"))
        || prev.is_some_and(|token| word(token, "FOR") || word(token, "FOREACH"))
            && next.is_some_and(|token| word(token, "IN") || matches!(token, Token::Comma))
}

fn is_opaque_sql_keyword(token: &Token, next: Option<&Token>) -> bool {
    [
        "TABLE", "LOCK", "EXECUTE", "CALL", "COPY", "TRUNCATE", "CREATE", "ALTER", "DROP",
        "VACUUM", "ANALYZE", "CLUSTER", "REINDEX", "REFRESH", "DO",
    ]
    .iter()
    .any(|name| word(token, name))
        || (word(token, "RETURN") && next.is_some_and(|next| word(next, "QUERY")))
}
