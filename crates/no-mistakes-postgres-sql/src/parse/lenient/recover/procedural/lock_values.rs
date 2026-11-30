use super::{assignment, boundary, declaration, labels::unlabeled, word, BodyState};
use sqlparser::ast::Expr;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::ops::Range;

impl BodyState {
    pub(in super::super) fn lock_values(&mut self, tokens: &[TokenWithSpan]) -> Vec<Expr> {
        let located: Vec<_> = tokens
            .iter()
            .filter(|token| !matches!(token.token, Token::Whitespace(_)))
            .collect();
        let bare: Vec<_> = located.iter().map(|token| &token.token).collect();
        let mut ranges = Vec::new();
        value_ranges(self, &bare, 0, &mut ranges);
        ranges
            .into_iter()
            .filter_map(|range| parse_value(&located[range]))
            .collect()
    }
}

fn parse_value(located: &[&TokenWithSpan]) -> Option<Expr> {
    let mut tokens = located.iter().map(|token| (*token).clone()).collect();
    super::super::query_locks::rewrite_located(&mut tokens);
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    let value = parser.parse_expr().ok()?;
    (parser.peek_token().token == Token::EOF).then_some(value)
}

fn value_ranges(
    state: &mut BodyState,
    code: &[&Token],
    origin: usize,
    ranges: &mut Vec<Range<usize>>,
) {
    let body = unlabeled(code);
    let offset = origin + code.len() - body.len();
    let Some((first, tail)) = body.split_first() else {
        return;
    };
    let value = if word(first, "DECLARE") {
        state.declarations = true;
        declaration_value(tail).map(|at| at + 1)
    } else if word(first, "BEGIN") {
        state.declarations = false;
        value_ranges(state, tail, offset + 1, ranges);
        None
    } else if word(first, "END") {
        state.declarations = false;
        None
    } else if state.declarations {
        declaration_value(body)
    } else if ["ELSE", "LOOP", "EXCEPTION"]
        .iter()
        .any(|name| word(first, name))
    {
        value_ranges(state, tail, offset + 1, ranges);
        None
    } else if word(first, "CASE") {
        if let Some(at) = boundary(body, "WHEN") {
            if at > 1 {
                ranges.push(offset + 1..offset + at);
            }
            value_ranges(state, &body[at..], offset + at, ranges);
        }
        None
    } else if ["IF", "ELSIF", "WHEN"].iter().any(|name| word(first, name)) {
        control_ranges(state, body, offset, "THEN", ranges);
        None
    } else if ["FOR", "WHILE", "FOREACH"]
        .iter()
        .any(|name| word(first, name))
    {
        control_ranges(state, body, offset, "LOOP", ranges);
        None
    } else if word(first, "RAISE") {
        ranges.extend(raise_arguments(tail, offset + 1));
        None
    } else {
        assignment::operator(body)
            .filter(|&at| assignment::target(&body[..at]))
            .map(|at| at + 1)
    };
    if let Some(at) = value {
        ranges.push(offset + at..offset + body.len());
    }
}

fn control_ranges(
    state: &mut BodyState,
    body: &[&Token],
    offset: usize,
    boundary_word: &str,
    ranges: &mut Vec<Range<usize>>,
) {
    if let Some(at) = boundary(body, boundary_word) {
        if ["WHILE", "IF", "ELSIF", "WHEN"]
            .iter()
            .any(|name| word(body[0], name))
        {
            ranges.push(offset + 1..offset + at);
        }
        value_ranges(state, &body[at + 1..], offset + at + 1, ranges);
    }
}

fn declaration_value(body: &[&Token]) -> Option<usize> {
    declaration::matches(body).then_some(())?;
    Some(declaration::initializer(body.get(1..)?)? + 2)
}

fn raise_arguments(code: &[&Token], offset: usize) -> Vec<Range<usize>> {
    let level = code.first().is_some_and(|token| {
        ["DEBUG", "LOG", "INFO", "NOTICE", "WARNING", "EXCEPTION"]
            .iter()
            .any(|level| word(token, level))
    });
    let code = &code[usize::from(level)..];
    let offset = offset + usize::from(level);
    if !matches!(
        code.first(),
        Some(Token::SingleQuotedString(_) | Token::EscapedStringLiteral(_))
    ) {
        return Vec::new();
    }
    let [_, Token::Comma, arguments @ ..] = code else {
        return Vec::new();
    };
    let mut at = offset + 2;
    assignment::comma_parts(arguments)
        .into_iter()
        .flatten()
        .map(|argument| {
            let start = at;
            let end = start + argument.len();
            at = end + 1;
            start..end
        })
        .collect()
}
