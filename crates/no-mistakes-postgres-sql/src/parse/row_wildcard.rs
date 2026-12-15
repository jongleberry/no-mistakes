//! Rewrite parenthesized row wildcards `(expr).*` in projection lists, then restore the AST.
use super::PostgresParseError;
use sqlparser::{
    ast::Expr,
    keywords::Keyword,
    parser::Parser,
    tokenizer::{Span, Token, TokenWithSpan, Word},
};

mod restore;

#[derive(Default)]
pub(crate) struct RowWildcards {
    entries: Vec<(String, Expr)>,
}

pub(crate) fn prepare(tokens: &mut Vec<TokenWithSpan>) -> RowWildcards {
    if !has_rparen_period_star(tokens) {
        return RowWildcards::default();
    }
    let prefix = collision_free_prefix(tokens);
    let mut next_id = 0usize;
    prepare_with(tokens, &prefix, &mut next_id)
}

fn prepare_with(
    tokens: &mut Vec<TokenWithSpan>,
    prefix: &str,
    next_id: &mut usize,
) -> RowWildcards {
    let significant: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter_map(|(i, tok)| (!matches!(tok.token, Token::Whitespace(_))).then_some(i))
        .collect();
    let opening = paren_pairs(tokens, &significant);
    let mut matches: Vec<(usize, usize, String, Expr)> = Vec::new();
    for cursor in 0..significant.len().saturating_sub(2) {
        let is_site = tokens[significant[cursor]].token == Token::RParen
            && tokens[significant[cursor + 1]].token == Token::Period
            && tokens[significant[cursor + 2]].token == Token::Mul;
        if !is_site {
            continue;
        }
        let Some(open_pos) = opening[cursor]
            .filter(|&open| in_projection_position(tokens, &significant, &opening, open))
        else {
            continue;
        };
        let (start_tok, end_tok) = (significant[open_pos], significant[cursor]);
        let Some(expr) = parse_inner_expr(&tokens[start_tok..=end_tok], prefix, next_id) else {
            continue;
        };
        let name = format!("{prefix}{}", *next_id);
        *next_id += 1;
        // Inner sites wholly inside this outer span are already restored in `expr`.
        while matches.last().is_some_and(|&(s, _, _, _)| s >= start_tok) {
            matches.pop();
        }
        matches.push((start_tok, end_tok, name, expr));
    }
    if matches.is_empty() {
        return RowWildcards::default();
    }
    let entries = apply_replacements(tokens, matches);
    RowWildcards { entries }
}

fn parse_inner_expr(slice: &[TokenWithSpan], prefix: &str, next_id: &mut usize) -> Option<Expr> {
    let mut inner_tokens = slice.to_vec();
    let nested = prepare_with(&mut inner_tokens, prefix, next_id);
    let dialect = crate::source::dialect_for(&inner_tokens);
    let mut parser = Parser::new(dialect).with_tokens_with_locations(inner_tokens);
    let mut expr = parser.parse_expr().ok()?;
    if parser.peek_token().token != Token::EOF || !nested.restore(&mut expr) {
        return None;
    }
    Some(expr)
}

fn apply_replacements(
    tokens: &mut Vec<TokenWithSpan>,
    matches: Vec<(usize, usize, String, Expr)>,
) -> Vec<(String, Expr)> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut entries = Vec::with_capacity(matches.len());
    let mut iter = matches.into_iter().peekable();
    let mut i = 0usize;
    while i < tokens.len() {
        if let Some((start, end, name, expr)) = iter.next_if(|&(s, _, _, _)| s == i) {
            let span = Span {
                start: tokens[start].span.start,
                end: tokens[end].span.end,
            };
            out.push(TokenWithSpan::new(
                Token::Word(Word {
                    value: name.clone(),
                    quote_style: None,
                    keyword: Keyword::NoKeyword,
                }),
                span,
            ));
            entries.push((name, expr));
            i = end + 1;
            continue;
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    *tokens = out;
    entries
}

fn has_rparen_period_star(tokens: &[TokenWithSpan]) -> bool {
    let mut stage = 0u8;
    for tok in tokens {
        match tok.token {
            Token::Whitespace(_) => continue,
            Token::RParen => stage = 1,
            Token::Period if stage == 1 => stage = 2,
            Token::Mul if stage == 2 => return true,
            _ => stage = 0,
        }
    }
    false
}

fn collision_free_prefix(tokens: &[TokenWithSpan]) -> String {
    let mut prefix = String::from("__nm_row_star_");
    while tokens.iter().any(
        |tok| matches!(&tok.token, Token::Word(word) if word.value.starts_with(prefix.as_str())),
    ) {
        prefix.push('_');
    }
    prefix
}

fn paren_pairs(tokens: &[TokenWithSpan], significant: &[usize]) -> Vec<Option<usize>> {
    let mut opening = vec![None; significant.len()];
    let mut stack = Vec::new();
    for (pos, &idx) in significant.iter().enumerate() {
        match tokens[idx].token {
            Token::LParen => stack.push(pos),
            Token::RParen => opening[pos] = stack.pop(),
            _ => {}
        }
    }
    opening
}

fn in_projection_position(
    tokens: &[TokenWithSpan],
    significant: &[usize],
    opening: &[Option<usize>],
    open_pos: usize,
) -> bool {
    let Some(prev_pos) = open_pos.checked_sub(1) else {
        return false;
    };
    match &tokens[significant[prev_pos]].token {
        Token::Comma => true,
        Token::Word(w) if w.quote_style.is_none() => matches!(
            w.keyword,
            Keyword::SELECT | Keyword::DISTINCT | Keyword::ALL | Keyword::RETURNING
        ),
        Token::RParen => opening[prev_pos]
            .and_then(|on_open| on_open.checked_sub(2))
            .is_some_and(|distinct_pos| {
                keyword(&tokens[significant[distinct_pos]].token, Keyword::DISTINCT)
                    && keyword(&tokens[significant[distinct_pos + 1]].token, Keyword::ON)
            }),
        _ => false,
    }
}

fn keyword(token: &Token, expected: Keyword) -> bool {
    matches!(token, Token::Word(w) if w.quote_style.is_none() && w.keyword == expected)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
