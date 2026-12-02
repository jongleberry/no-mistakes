use super::{assignment, boundary, declaration, labels::unlabeled, word};
use sqlparser::ast::Expr;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::ops::Range;

mod commands;
use commands::{append_parts, cursor_arguments, execute_using, raise_values, RangeList};

pub(in super::super) fn lock_values(tokens: &[TokenWithSpan]) -> Vec<Expr> {
    let located: Vec<_> = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    let bare: Vec<_> = located.iter().map(|token| &token.token).collect();
    let mut ranges = Vec::new();
    value_ranges(&bare, 0, &mut ranges);
    ranges
        .into_iter()
        .filter_map(|range| parse_value(&located[range]))
        .collect()
}

fn parse_value(located: &[&TokenWithSpan]) -> Option<Expr> {
    let mut tokens = located.iter().map(|token| (*token).clone()).collect();
    super::super::query_locks::rewrite_located(&mut tokens);
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    let value = parser.parse_expr().ok()?;
    (parser.peek_token().token == Token::EOF).then_some(value)
}

fn value_ranges(code: &[&Token], origin: usize, ranges: &mut RangeList) {
    let body = unlabeled(code);
    let offset = origin + code.len() - body.len();
    let Some((first, tail)) = body.split_first() else {
        return;
    };
    let value = if word(first, "DECLARE") {
        declaration_value(tail).map(|at| at + 1)
    } else if word(first, "BEGIN") {
        value_ranges(tail, offset + 1, ranges);
        None
    } else if word(first, "END") {
        None
    } else if ["ELSE", "LOOP", "EXCEPTION"]
        .iter()
        .any(|name| word(first, name))
    {
        value_ranges(tail, offset + 1, ranges);
        None
    } else if word(first, "CASE") {
        if let Some(at) = boundary(body, "WHEN") {
            if at > 1 {
                ranges.push(offset + 1..offset + at);
            }
            value_ranges(&body[at..], offset + at, ranges);
        }
        None
    } else if ["IF", "ELSIF", "ELSEIF", "WHEN"]
        .iter()
        .any(|name| word(first, name))
    {
        control_ranges(body, offset, "THEN", ranges);
        None
    } else if ["FOR", "WHILE", "FOREACH"]
        .iter()
        .any(|name| word(first, name))
    {
        control_ranges(body, offset, "LOOP", ranges);
        None
    } else if word(first, "EXIT") || word(first, "CONTINUE") {
        boundary(body, "WHEN").map(|at| at + 1)
    } else if word(first, "RAISE") {
        raise_values(body, offset, ranges);
        None
    } else if word(first, "ASSERT") {
        append_parts(tail, offset + 1, ranges, Some);
        None
    } else if word(first, "OPEN") {
        cursor_arguments(tail, offset + 1, ranges);
        if boundary(body, "FOR")
            .is_some_and(|at| body.get(at + 1).is_some_and(|token| word(token, "EXECUTE")))
        {
            execute_using(body, offset, ranges);
        }
        None
    } else if ["EXECUTE", "RETURN"].iter().any(|name| word(first, name))
        && body.iter().take(3).any(|token| word(token, "EXECUTE"))
    {
        execute_using(body, offset, ranges);
        None
    } else if word(first, "FETCH") || word(first, "MOVE") {
        let end = boundary(body, "INTO").unwrap_or(body.len());
        if let Some((start, count)) = super::commands::cursor_count(&body[1..end]) {
            let start = offset + 1 + start;
            ranges.push(start..start + count.len());
        }
        None
    } else {
        assignment::operator(body)
            .filter(|&at| assignment::target(&body[..at]))
            .map(|at| {
                if body[..at]
                    .iter()
                    .any(|token| matches!(token, Token::LBracket))
                {
                    ranges.push(offset..offset + at);
                }
                at + 1
            })
            .or_else(|| declaration_value(body))
    };
    if let Some(at) = value {
        ranges.push(offset + at..offset + body.len());
    }
}

fn control_ranges(body: &[&Token], offset: usize, boundary_word: &str, ranges: &mut RangeList) {
    if let Some(at) = boundary(body, boundary_word) {
        if word(body[0], "WHEN") {
            append_parts(&body[1..at], offset + 1, ranges, Some);
        } else if ["WHILE", "IF", "ELSIF", "ELSEIF"]
            .iter()
            .any(|name| word(body[0], name))
        {
            ranges.push(offset + 1..offset + at);
        } else if word(body[0], "FOR") {
            ranges.extend(integer_bounds(&body[..at], offset));
            if let Some(start) = boundary(&body[..at], "IN").map(|at| at + 1) {
                let source = &body[start..at];
                if source.first().is_some_and(|token| word(token, "EXECUTE")) {
                    execute_using(source, offset + start, ranges);
                } else {
                    cursor_arguments(source, offset + start, ranges);
                }
            }
        } else if word(body[0], "FOREACH") {
            if let Some(start) = super::commands::foreach_array_start(&body[..at]) {
                ranges.push(offset + start..offset + at);
            }
        }
        value_ranges(&body[at + 1..], offset + at + 1, ranges);
    }
}

fn integer_bounds(header: &[&Token], offset: usize) -> Vec<Range<usize>> {
    let Some(mut start) = boundary(header, "IN").map(|at| at + 1) else {
        return Vec::new();
    };
    if header
        .get(start)
        .is_some_and(|token| word(token, "REVERSE"))
    {
        start += 1;
    }
    let Some((lower_end, upper_start)) = range_separator(&header[start..]) else {
        return Vec::new();
    };
    let upper_start = start + upper_start;
    let step = boundary(header, "BY");
    let upper_end = step.unwrap_or(header.len());
    if upper_start >= upper_end {
        return Vec::new();
    }
    let mut ranges = vec![
        offset + start..offset + start + lower_end,
        offset + upper_start..offset + upper_end,
    ];
    if let Some(step) = step {
        ranges.push(offset + step + 1..offset + header.len());
    }
    ranges
}

fn range_separator(tokens: &[&Token]) -> Option<(usize, usize)> {
    tokens.iter().enumerate().find_map(|(index, token)| {
        if super::ranges::marker(token) {
            return Some((index, index + 1));
        }
        match (token, tokens.get(index + 1)?) {
            (Token::Period, Token::Period) => Some((index, index + 2)),
            (Token::Number(value, false), Token::Period) if value.ends_with('.') => {
                Some((index + 1, index + 2))
            }
            (Token::Period, Token::Number(value, false)) if value.starts_with('.') => {
                Some((index, index + 1))
            }
            _ => None,
        }
    })
}

fn declaration_value(body: &[&Token]) -> Option<usize> {
    declaration::matches(body).then_some(())?;
    Some(declaration::initializer(body.get(1..)?)? + 2)
}
