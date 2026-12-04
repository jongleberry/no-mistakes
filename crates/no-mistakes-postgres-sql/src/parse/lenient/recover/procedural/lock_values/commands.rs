use super::{assignment, boundary, word};
use sqlparser::tokenizer::Token;
use std::ops::Range;

pub(super) type RangeList = Vec<Range<usize>>;

pub(super) fn append_parts<'a>(
    tokens: &'a [&'a Token],
    mut offset: usize,
    ranges: &mut RangeList,
    value: impl Fn(&'a [&'a Token]) -> Option<&'a [&'a Token]>,
) {
    for part in assignment::comma_parts(tokens).into_iter().flatten() {
        let end = offset + part.len();
        if let Some(expr) = value(part).filter(|expr| !expr.is_empty()) {
            ranges.push(end - expr.len()..end);
        }
        offset = end + 1;
    }
}

pub(super) fn cursor_arguments(body: &[&Token], offset: usize, ranges: &mut RangeList) {
    if let Some((start, args)) = super::super::commands::bound_cursor_args(body) {
        append_parts(args, offset + start, ranges, |arg| {
            Some(super::super::commands::cursor_arg_value(arg))
        });
    }
}

pub(super) fn open_values(body: &[&Token], offset: usize, ranges: &mut RangeList) {
    cursor_arguments(&body[1..], offset + 1, ranges);
    if let Some(at) = boundary(body, "FOR").map(|at| at + 1) {
        if body.get(at).is_some_and(|token| word(token, "EXECUTE")) {
            execute_values(&body[at..], offset + at, ranges);
        }
    }
}

pub(super) fn execute_start(body: &[&Token]) -> Option<usize> {
    match body {
        [execute, ..] if word(execute, "EXECUTE") => Some(0),
        [ret, query, execute, ..]
            if word(ret, "RETURN") && word(query, "QUERY") && word(execute, "EXECUTE") =>
        {
            Some(2)
        }
        _ => None,
    }
}

pub(super) fn execute_values(body: &[&Token], offset: usize, ranges: &mut RangeList) {
    let using = boundary(body, "USING");
    let into = boundary(body, "INTO");
    let command_end = using.into_iter().chain(into).min().unwrap_or(body.len());
    ranges.push(offset + 1..offset + command_end);
    if let Some(at) = using {
        let end = into.filter(|&end| end > at).unwrap_or(body.len());
        append_parts(&body[at + 1..end], offset + at + 1, ranges, Some);
    }
}

pub(super) fn raise_values(body: &[&Token], offset: usize, ranges: &mut RangeList) {
    let level = body.get(1).is_some_and(|token| {
        ["DEBUG", "LOG", "INFO", "NOTICE", "WARNING", "EXCEPTION"]
            .iter()
            .any(|level| word(token, level))
    });
    let head = 1 + usize::from(level);
    let suffix = boundary(body, "USING").unwrap_or(body.len());
    if let [format, Token::Comma, args @ ..] = &body[head..suffix] {
        if matches!(
            format,
            Token::SingleQuotedString(_)
                | Token::EscapedStringLiteral(_)
                | Token::UnicodeStringLiteral(_)
                | Token::DollarQuotedString(_)
        ) {
            append_parts(args, offset + head + 2, ranges, Some);
        }
    }
    if suffix < body.len() {
        append_parts(
            &body[suffix + 1..],
            offset + suffix + 1,
            ranges,
            |part| match part {
                [Token::Word(_), Token::Eq | Token::Assignment, expr @ ..] => Some(expr),
                _ => None,
            },
        );
    }
}

pub(super) fn integer_bounds(header: &[&Token], offset: usize) -> RangeList {
    let Some(mut start) = boundary(header, "IN").map(|at| at + 1) else {
        return Vec::new();
    };
    if header
        .get(start)
        .is_some_and(|token| word(token, "REVERSE"))
    {
        start += 1;
    }
    let Some(range) = header[start..]
        .iter()
        .position(|token| super::super::ranges::marker(token))
    else {
        return Vec::new();
    };
    let lower_end = start + range;
    let upper_start = lower_end + 1;
    let step = boundary(header, "BY");
    let upper_end = step.unwrap_or(header.len());
    if upper_start >= upper_end {
        return Vec::new();
    }
    let mut ranges = vec![
        offset + start..offset + lower_end,
        offset + upper_start..offset + upper_end,
    ];
    if let Some(step) = step {
        ranges.push(offset + step + 1..offset + header.len());
    }
    ranges
}
