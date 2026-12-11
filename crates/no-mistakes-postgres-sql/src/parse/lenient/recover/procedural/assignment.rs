use crate::source::ProceduralDialect;
use sqlparser::ast::Expr;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn target_end(code: &[&Token]) -> Option<usize> {
    starts_assignment(code).then_some(())?;
    operator(code).filter(|&at| target(&code[..at]))
}

pub(super) fn starts_assignment(code: &[&Token]) -> bool {
    matches!(
        code,
        [root, Token::Assignment | Token::Eq | Token::Period | Token::LBracket, ..]
            if super::label(root)
    )
}

pub(in super::super) fn target(code: &[&Token]) -> bool {
    value(code).is_some_and(|target| lvalue(&target))
}

pub(super) fn expression(code: &[&Token]) -> bool {
    value(code).is_some()
}

pub(super) fn value(code: &[&Token]) -> Option<Expr> {
    (!code.is_empty()).then_some(())?;
    // A procedural range delimiter cannot occur inside an SQL expression.
    (!code.iter().any(|token| super::ranges::marker(token))).then_some(())?;
    parse_value(
        code.iter()
            .map(|token| TokenWithSpan::wrap((*token).clone()))
            .collect(),
    )
}

pub(super) fn parse_value(mut tokens: Vec<TokenWithSpan>) -> Option<Expr> {
    if !super::super::between::normalize_symmetric(&mut tokens) {
        return None;
    }
    super::super::query_locks::rewrite_located(&mut tokens);
    crate::parse::named_arguments::accept_infix(&mut tokens);
    let mut parser = Parser::new(&ProceduralDialect).with_tokens_with_locations(tokens);
    let mut expression = parser.parse_expr().ok()?;
    crate::parse::named_arguments::rewrite(&mut expression);
    (parser.peek_token().token == Token::EOF).then_some(expression)
}

fn lvalue(expr: &Expr) -> bool {
    match expr {
        Expr::Identifier(_) | Expr::CompoundIdentifier(_) => true,
        Expr::CompoundFieldAccess { root, .. } => lvalue(root),
        _ => false,
    }
}

pub(super) fn operator(code: &[&Token]) -> Option<usize> {
    let mut nested = 0usize;
    for (at, token) in code.iter().enumerate() {
        match token {
            Token::LParen | Token::LBracket => nested += 1,
            Token::RParen | Token::RBracket => nested = nested.saturating_sub(1),
            Token::Assignment | Token::Eq if nested == 0 => return Some(at),
            _ => {}
        }
    }
    None
}

pub(in super::super) fn comma_parts<'a>(code: &'a [&'a Token]) -> Option<Vec<&'a [&'a Token]>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    for (at, token) in code.iter().enumerate() {
        match token {
            Token::LParen | Token::LBracket => depth += 1,
            Token::RParen | Token::RBracket => depth = depth.checked_sub(1)?,
            Token::Comma if depth == 0 => {
                parts.push(&code[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    parts.push(&code[start..]);
    Some(parts)
}
