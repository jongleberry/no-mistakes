//! Subscripts, slice bounds, and fields of an assignment target.
//!
//! sqlparser's assignment target holds only names, so compatibility parsing drops
//! the brackets. They are read back from the tokens the statement was parsed from.
use super::super::PlaceholderPositions;
use crate::statement_facts::SqlSubscriptRead;
use sqlparser::ast::{Expr, Ident, ObjectNamePart};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

mod names;
mod reads;
pub(in crate::statements) use names::TargetNames;

/// `None` when the target is a whole column. Otherwise what every subscript and
/// slice bound reads, with [`SqlSubscriptRead::Unproven`] for any part of the
/// target that cannot be read.
pub(super) fn target_part(
    name: Option<&ObjectNamePart>,
    tokens: &[TokenWithSpan],
    positions: PlaceholderPositions<'_>,
    names: &TargetNames,
) -> Option<Vec<SqlSubscriptRead>> {
    let unreadable = Some(vec![SqlSubscriptRead::Unproven { text: None }]);
    let Some(ObjectNamePart::Identifier(base)) = name else {
        return unreadable;
    };
    let Some(mut at) = after_name(tokens, base) else {
        return unreadable;
    };
    let mut part: Option<Vec<SqlSubscriptRead>> = None;
    loop {
        at = significant(tokens, at);
        match tokens.get(at).map(|token| &token.token) {
            // A field name; its own brackets follow.
            Some(Token::Period) => at = significant(tokens, at + 1) + 1,
            Some(Token::LBracket) => {
                let Some((close, bounds)) = subscript(tokens, at) else {
                    return unreadable;
                };
                let found = part.get_or_insert_default();
                for bound in bounds {
                    if significant(bound, 0) < bound.len() {
                        bound_reads(bound, positions, names, found);
                    }
                }
                at = close + 1;
                continue;
            }
            Some(Token::Eq | Token::Comma | Token::RParen) => return part,
            _ => return unreadable,
        }
        part.get_or_insert_default();
    }
}

/// Whether an element or slice such as `EXCLUDED.a[1:2]` reads nothing that a replay can change.
pub(super) fn is_stable(
    expr: &Expr,
    positions: PlaceholderPositions<'_>,
    names: &TargetNames,
) -> bool {
    let mut found = Vec::new();
    reads::of(expr, positions, names, &mut found);
    found.is_empty()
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

fn bound_reads(
    tokens: &[TokenWithSpan],
    positions: PlaceholderPositions<'_>,
    names: &TargetNames,
    found: &mut Vec<SqlSubscriptRead>,
) {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens.to_vec());
    match parser.parse_expr() {
        Ok(expr) if parser.peek_token().token == Token::EOF => {
            reads::of(&expr, positions, names, found);
        }
        _ => found.push(SqlSubscriptRead::Unproven {
            text: Some(tokens.iter().map(|at| at.token.to_string()).collect()),
        }),
    }
}
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
