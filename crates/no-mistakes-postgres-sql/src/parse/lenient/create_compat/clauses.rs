use super::super::pg_ident;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};

fn mask(tokens: &mut [TokenWithSpan], code: &[usize], start: usize, end: usize) {
    for at in &code[start..end] {
        tokens[*at].token = Token::Whitespace(Whitespace::Space);
    }
}

#[path = "clauses/modifiers.rs"]
mod modifiers;
pub(super) use modifiers::column_modifiers;

fn at_column_depth(tokens: &[TokenWithSpan], code: &[usize], body: usize, at: usize) -> bool {
    if at <= body {
        return false;
    }
    let mut depth = 0usize;
    for pos in body..at {
        match tokens[code[pos]].token {
            Token::LParen => depth += 1,
            Token::RParen => {
                let Some(next) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next;
            }
            _ => {}
        }
    }
    depth == 1
}

pub(super) fn generated_default(tokens: &mut [TokenWithSpan], code: &[usize]) -> bool {
    for at in 0..code.len().saturating_sub(5) {
        if ["GENERATED", "BY", "DEFAULT", "AS"]
            .iter()
            .enumerate()
            .all(|(offset, name)| word(&tokens[code[at + offset]].token, name))
            && tokens[code[at + 4]].token == Token::LParen
            && stored_after_expression(tokens, code, at + 4)
        {
            tokens[code[at + 1]].token = Token::Whitespace(Whitespace::Space);
            tokens[code[at + 2]].token = Token::make_keyword("ALWAYS");
            return true;
        }
    }
    false
}

fn stored_after_expression(tokens: &[TokenWithSpan], code: &[usize], open: usize) -> bool {
    let mut depth = 0;
    for at in open..code.len() {
        match tokens[code[at]].token {
            Token::LParen => depth += 1,
            Token::RParen => {
                depth -= 1;
                if depth == 0 {
                    return code
                        .get(at + 1)
                        .is_some_and(|next| word(&tokens[*next].token, "STORED"));
                }
            }
            _ => {}
        }
    }
    false
}

pub(super) fn table_options(tokens: &mut [TokenWithSpan], code: &[usize]) -> bool {
    let Some(at) = table_body_close(tokens, code).map(|close| close + 1) else {
        return false;
    };
    if at + 2 != code.len() {
        return false;
    }
    let without_oids =
        word(&tokens[code[at]].token, "WITHOUT") && word(&tokens[code[at + 1]].token, "OIDS");
    let using_method =
        word(&tokens[code[at]].token, "USING") && pg_ident::col_id(&tokens[code[at + 1]].token);
    if without_oids || using_method {
        mask(tokens, code, at, at + 2);
        return true;
    }
    false
}

fn table_body_close(tokens: &[TokenWithSpan], code: &[usize]) -> Option<usize> {
    let plain: Vec<_> = code.iter().map(|at| tokens[*at].token.clone()).collect();
    let open = pg_ident::table_head(&plain)?;
    if plain.get(open) != Some(&Token::LParen) {
        return None;
    }
    let mut depth = 0;
    for (at, token) in plain.iter().enumerate().skip(open) {
        match token {
            Token::LParen => depth += 1,
            Token::RParen => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn word(token: &Token, expected: &str) -> bool {
    matches!(token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}
