//! PostgreSQL expression index token normalization for catalog comparisons.
mod casts;
mod nesting;
pub use nesting::strip_redundant_nesting;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

pub fn catalog_tokens(expression: &str) -> Option<Vec<Token>> {
    let raw = tokens(expression)?;
    let Some(mut parsed) = crate::parse_postgres_expression(expression) else {
        return Some(raw);
    };
    nesting::strip_redundant_nesting(&mut parsed);
    match tokens(&parsed.to_string()) {
        Some(normalized) if parentheses_only(&raw, &normalized) => Some(normalized),
        _ => Some(raw),
    }
}

fn parentheses_only(left: &[Token], right: &[Token]) -> bool {
    fn significant(tokens: &[Token]) -> impl Iterator<Item = &Token> {
        tokens
            .iter()
            .filter(|token| !matches!(token, Token::LParen | Token::RParen))
    }
    significant(left).eq(significant(right))
}

pub fn tokens(expression: &str) -> Option<Vec<Token>> {
    let mut tokens: Vec<_> = Tokenizer::new(&PostgreSqlDialect {}, expression)
        .tokenize()
        .ok()?
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .map(|token| match token {
            Token::Word(mut word) if word.quote_style.is_none() => {
                word.value.make_ascii_lowercase();
                Token::Word(word)
            }
            other => other,
        })
        .collect();
    casts::normalize(&mut tokens);
    normalize_rows(&mut tokens);
    while matches!(tokens.first(), Some(Token::LParen)) {
        let mut depth = 0;
        let enclosing = tokens.iter().enumerate().all(|(index, token)| {
            match token {
                Token::LParen => depth += 1,
                Token::RParen => depth -= 1,
                _ => {}
            }
            depth > 0 || index == tokens.len() - 1
        });
        if !enclosing || depth != 0 || tokens.last() != Some(&Token::RParen) {
            break;
        }
        tokens.pop();
        tokens.remove(0);
    }
    Some(tokens)
}

fn normalize_rows(tokens: &mut Vec<Token>) {
    let mut parentheses = Vec::new();
    let mut remove = vec![false; tokens.len()];
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::LParen => parentheses.push((index, false)),
            Token::Comma => {
                if let Some((_, comma)) = parentheses.last_mut() {
                    *comma = true;
                }
            }
            Token::RParen => {
                let Some((open, true)) = parentheses.pop() else {
                    continue;
                };
                if open > 0
                    && matches!(&tokens[open - 1], Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("row"))
                    && (open < 2 || tokens[open - 2] != Token::Period)
                {
                    remove[open - 1] = true;
                }
            }
            _ => {}
        }
    }
    let mut index = 0;
    tokens.retain(|_| {
        let keep = !remove[index];
        index += 1;
        keep
    });
}
