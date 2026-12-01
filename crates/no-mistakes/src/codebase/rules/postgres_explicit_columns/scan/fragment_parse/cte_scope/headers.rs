use super::super::{is_kw, next_code, read_cte_name};
use super::CteFrame;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn consume_expected_cte(
    current: &mut CteFrame,
    tokens: &[TokenWithSpan],
    i: usize,
    token: &TokenWithSpan,
) -> Option<usize> {
    if !current.with_recursive && is_kw(token, Keyword::RECURSIVE) {
        current.with_recursive = true;
        return Some(consume_recursive_from(current, tokens, i + 1));
    }
    if current.with_recursive {
        return Some(consume_recursive_from(current, tokens, i));
    }
    start_non_recursive_cte(current, tokens, i)
}

pub(super) fn consume_with(
    current: &mut CteFrame,
    tokens: &[TokenWithSpan],
    index: usize,
) -> usize {
    let Some((next_i, next_tok)) = next_code(tokens, index) else {
        current.in_with = true;
        current.with_recursive = false;
        current.expecting_cte = true;
        return index;
    };
    if is_kw(next_tok, Keyword::RECURSIVE) {
        current.in_with = true;
        current.with_recursive = true;
        return consume_recursive_from(current, tokens, next_i + 1);
    }
    if let Some(after) = start_non_recursive_cte(current, tokens, next_i) {
        current.in_with = true;
        current.with_recursive = false;
        return after;
    }
    index
}

pub(super) fn consume_with_comma(
    current: &mut CteFrame,
    tokens: &[TokenWithSpan],
    index: usize,
) -> usize {
    if next_code(tokens, index).is_none() {
        current.expecting_cte = true;
        return index;
    }
    if current.with_recursive {
        return consume_recursive_from(current, tokens, index);
    }
    start_non_recursive_cte(current, tokens, index).unwrap_or(index)
}

fn consume_recursive_from(
    current: &mut CteFrame,
    tokens: &[TokenWithSpan],
    index: usize,
) -> usize {
    if next_code(tokens, index).is_none() {
        current.expecting_cte = true;
        return index;
    }
    scan_recursive_siblings(tokens, index, &mut current.ctes_in_scope);
    read_cte_name(tokens, index)
        .filter(|(after, _)| cte_body_follows_or_eof(tokens, *after))
        .map_or(index, |(after, _)| after)
}

fn start_non_recursive_cte(
    current: &mut CteFrame,
    tokens: &[TokenWithSpan],
    index: usize,
) -> Option<usize> {
    let (after, name) = read_cte_name(tokens, index)?;
    cte_body_follows_or_eof(tokens, after).then(|| {
        current.pending_cte = Some(name);
        after
    })
}

fn scan_recursive_siblings(tokens: &[TokenWithSpan], mut index: usize, out: &mut Vec<String>) {
    let (mut depth, mut expect_cte) = (0usize, true);
    while let Some((i, token)) = next_code(tokens, index) {
        index = i + 1;
        if depth == 0 && matches!(token.token, Token::SemiColon) {
            break;
        }
        if expect_cte && depth == 0 {
            let Some((after, name)) =
                read_cte_name(tokens, i).filter(|(a, _)| cte_body_follows_or_eof(tokens, *a))
            else {
                break;
            };
            push_unique(out, name);
            index = after;
            expect_cte = false;
            continue;
        }
        match token.token {
            Token::LParen => depth += 1,
            Token::RParen if depth == 0 => break,
            Token::RParen => depth -= 1,
            Token::Comma if depth == 0 => expect_cte = true,
            _ if depth == 0 && is_main_query_start(token) => break,
            _ => {}
        }
    }
}

fn cte_body_follows_or_eof(tokens: &[TokenWithSpan], mut index: usize) -> bool {
    while let Some((i, tok)) = next_code(tokens, index) {
        if is_kw(tok, Keyword::NOT) || is_kw(tok, Keyword::MATERIALIZED) {
            index = i + 1;
            continue;
        }
        return matches!(tok.token, Token::LParen);
    }
    true
}

pub(super) fn is_main_query_start(token: &TokenWithSpan) -> bool {
    matches!(
        &token.token,
        Token::Word(w) if matches!(
            w.keyword,
            Keyword::SELECT
                | Keyword::INSERT
                | Keyword::UPDATE
                | Keyword::DELETE
                | Keyword::VALUES
                | Keyword::TABLE
                | Keyword::MERGE
        )
    )
}

pub(super) fn push_unique(out: &mut Vec<String>, name: String) {
    if !out.contains(&name) {
        out.push(name);
    }
}
