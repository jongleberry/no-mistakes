//! Classification of text that does not parse, from the SQL tokenizer's words.
//! Comments, strings and quoted names are not words, so they decide nothing.
use super::{is_placeholder, SqlAccess};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};

/// Split at `;` outside parentheses, dropping empty statements.
pub(super) fn statements(tokens: &[TokenWithSpan]) -> impl Iterator<Item = &[TokenWithSpan]> {
    let mut depth = 0usize;
    tokens
        .split(move |token| {
            match token.token {
                Token::LParen => depth += 1,
                Token::RParen => depth = depth.saturating_sub(1),
                Token::SemiColon => return depth == 0,
                _ => {}
            }
            false
        })
        .filter(|statement| !statement.is_empty())
}

/// The keyword of an unquoted word; `NoKeyword` for anything else.
fn keyword(tokens: &[TokenWithSpan], at: usize) -> Keyword {
    match tokens.get(at).map(|token| &token.token) {
        Some(Token::Word(word)) if word.quote_style.is_none() => word.keyword,
        _ => Keyword::NoKeyword,
    }
}

fn is(tokens: &[TokenWithSpan], at: usize, expected: &Token) -> bool {
    tokens.get(at).is_some_and(|token| token.token == *expected)
}

fn skip_parens(tokens: &[TokenWithSpan], mut at: usize) -> usize {
    while is(tokens, at, &Token::LParen) {
        at += 1;
    }
    at
}

/// How many `WITH` levels are read; deeper text is unknown, not a stack overflow.
const MAX_DEPTH: usize = 64;

pub(super) fn statement(tokens: &[TokenWithSpan]) -> SqlAccess {
    nested(tokens, 0)
}

fn nested(tokens: &[TokenWithSpan], depth: usize) -> SqlAccess {
    let tokens = &tokens[skip_parens(tokens, 0)..];
    match keyword(tokens, 0) {
        Keyword::SELECT | Keyword::TABLE | Keyword::VALUES if selects_into(tokens) => {
            SqlAccess::Write
        }
        Keyword::SELECT | Keyword::TABLE | Keyword::VALUES => SqlAccess::Read,
        Keyword::WITH => with(tokens, depth),
        Keyword::ALTER
        | Keyword::COMMENT
        | Keyword::CREATE
        | Keyword::DROP
        | Keyword::GRANT
        | Keyword::REVOKE
        | Keyword::TRUNCATE => SqlAccess::Write,
        word if writes_rows(word) => SqlAccess::Write,
        _ => SqlAccess::Unknown,
    }
}

fn writes_rows(word: Keyword) -> bool {
    matches!(
        word,
        Keyword::INSERT | Keyword::UPDATE | Keyword::DELETE | Keyword::MERGE
    )
}

/// `INTO` is reserved, so it is a clause unless it follows `.` or `AS`.
fn selects_into(tokens: &[TokenWithSpan]) -> bool {
    (1..tokens.len()).any(|at| {
        keyword(tokens, at) == Keyword::INTO
            && keyword(tokens, at - 1) != Keyword::AS
            && !is(tokens, at - 1, &Token::Period)
    })
}

fn with(tokens: &[TokenWithSpan], depth: usize) -> SqlAccess {
    if (0..tokens.len()).any(|at| has_writing_body(tokens, at)) {
        return SqlAccess::Write;
    }
    if depth == MAX_DEPTH {
        return SqlAccess::Unknown;
    }
    let (main, list) = cte_list(tokens, depth);
    SqlAccess::all([list, nested(&tokens[main..], depth + 1)])
}

/// `AS [NOT] [MATERIALIZED] (` opening a data-modifying statement.
fn has_writing_body(tokens: &[TokenWithSpan], at: usize) -> bool {
    if keyword(tokens, at) != Keyword::AS {
        return false;
    }
    let open = body_open(tokens, at);
    is(tokens, open, &Token::LParen) && writes_rows(keyword(tokens, skip_parens(tokens, open)))
}

/// Where the body's `(` belongs, after the `AS` at `at`.
fn body_open(tokens: &[TokenWithSpan], at: usize) -> usize {
    let at = at + 1 + usize::from(keyword(tokens, at + 1) == Keyword::NOT);
    at + usize::from(keyword(tokens, at) == Keyword::MATERIALIZED)
}

/// The index after the `)` closing the `(` at `open`.
fn after_group(tokens: &[TokenWithSpan], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (at, token) in tokens.iter().enumerate().skip(open) {
        match token.token {
            Token::LParen => depth += 1,
            Token::RParen => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Where the statement after a CTE list starts, and what the list does. Each
/// body is classified by how it starts, so a value further in decides nothing.
/// A broken list is unknown, and stops at the word that should have been `AS`.
/// A placeholder can stand for a whole entry, which leaves only its comma.
fn cte_list(tokens: &[TokenWithSpan], depth: usize) -> (usize, SqlAccess) {
    let mut parts = Vec::new();
    let mut at = 1 + usize::from(keyword(tokens, 1) == Keyword::RECURSIVE);
    loop {
        let placeholder = matches!(tokens.get(at).map(|token| &token.token), Some(Token::Word(word)) if is_placeholder(&word.value));
        if placeholder {
            parts.push(SqlAccess::Unknown);
        }
        at += 1; // Past the CTE name.
        if placeholder && is(tokens, at, &Token::Comma) {
            at += 1; // The placeholder was a whole entry, so the list goes on.
            continue;
        }
        if is(tokens, at, &Token::LParen) {
            at = after_group(tokens, at).unwrap_or(tokens.len());
        }
        let open = body_open(tokens, at);
        let end = (keyword(tokens, at) == Keyword::AS && is(tokens, open, &Token::LParen))
            .then(|| after_group(tokens, open))
            .flatten();
        let Some(end) = end else {
            parts.push(SqlAccess::Unknown);
            return (at.min(tokens.len()), SqlAccess::all(parts));
        };
        parts.push(nested(&tokens[open + 1..end - 1], depth + 1));
        if !is(tokens, end, &Token::Comma) {
            return (end, SqlAccess::all(parts));
        }
        at = end + 1;
    }
}
