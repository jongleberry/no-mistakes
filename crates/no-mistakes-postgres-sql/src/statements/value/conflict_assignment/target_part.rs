//! Subscripts, slice bounds, and fields of an assignment target.
//!
//! sqlparser's assignment target holds only names, so compatibility parsing drops
//! the brackets. They are read back from the tokens the statement was parsed from.
use super::super::{from_expr_at, PlaceholderPositions};
use crate::statement_facts::SqlValueForm;
use sqlparser::ast::{Ident, ObjectNamePart};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

/// `None` when the target is a whole column. Otherwise the form of every
/// subscript and slice bound, with [`SqlValueForm::Other`] for any part of the
/// target that cannot be read.
pub(super) fn target_part(
    name: Option<&ObjectNamePart>,
    tokens: &[TokenWithSpan],
    positions: PlaceholderPositions<'_>,
) -> Option<Vec<SqlValueForm>> {
    let unreadable = Some(vec![SqlValueForm::Other]);
    let Some(ObjectNamePart::Identifier(base)) = name else {
        return unreadable;
    };
    let Some(mut at) = after_name(tokens, base) else {
        return unreadable;
    };
    let mut part: Option<Vec<SqlValueForm>> = None;
    loop {
        at = significant(tokens, at);
        match tokens.get(at).map(|token| &token.token) {
            // A field name; its own brackets follow.
            Some(Token::Period) => at = significant(tokens, at + 1) + 1,
            Some(Token::LBracket) => {
                let Some((close, bounds)) = subscript(tokens, at) else {
                    return unreadable;
                };
                part.get_or_insert_default().extend(
                    bounds
                        .into_iter()
                        .filter(|bound| significant(bound, 0) < bound.len())
                        .map(|bound| bound_form(bound, positions)),
                );
                at = close + 1;
                continue;
            }
            Some(Token::Eq | Token::Comma | Token::RParen) => return part,
            _ => return unreadable,
        }
        part.get_or_insert_default();
    }
}

fn after_name(tokens: &[TokenWithSpan], name: &Ident) -> Option<usize> {
    let at = tokens.partition_point(|token| token.span.start < name.span.start);
    matches!(tokens.get(at).map(|token| &token.token),
        Some(Token::Word(word)) if word.value == name.value)
    .then_some(at + 1)
}

fn significant(tokens: &[TokenWithSpan], mut at: usize) -> usize {
    while matches!(
        tokens.get(at).map(|token| &token.token),
        Some(Token::Whitespace(_))
    ) {
        at += 1;
    }
    at
}

/// The closing bracket and the one index or two slice bounds before it.
fn subscript(tokens: &[TokenWithSpan], open: usize) -> Option<(usize, Vec<&[TokenWithSpan]>)> {
    let mut depth = 0usize;
    let mut start = open + 1;
    let mut bounds = Vec::new();
    for (at, token) in tokens.iter().enumerate().skip(open + 1) {
        match token.token {
            Token::LBracket | Token::LParen => depth += 1,
            Token::RParen => depth = depth.checked_sub(1)?,
            Token::RBracket if depth > 0 => depth -= 1,
            Token::RBracket => {
                bounds.push(&tokens[start..at]);
                return Some((at, bounds));
            }
            Token::Colon if depth == 0 => {
                bounds.push(&tokens[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    None
}

fn bound_form(tokens: &[TokenWithSpan], positions: PlaceholderPositions<'_>) -> SqlValueForm {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens.to_vec());
    match parser.parse_expr() {
        Ok(expr) if parser.peek_token().token == Token::EOF => from_expr_at(&expr, positions),
        _ => SqlValueForm::Other,
    }
}
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
