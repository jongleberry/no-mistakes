use super::{assignment, boundary, declaration, labels::unlabeled, word, BodyState};
use sqlparser::ast::Expr;
use sqlparser::tokenizer::{Token, TokenWithSpan};

mod commands;
use commands::{
    append_parts, cursor_arguments, execute_start, execute_values, integer_bounds, open_values,
    raise_values, RangeList,
};

#[derive(Default)]
struct ValueRanges {
    ordinary: RangeList,
    procedure: RangeList,
    looped: bool,
    depth_exceeded: bool,
}

pub(super) fn lock_values(tokens: &[TokenWithSpan], state: &mut BodyState) -> Vec<Expr> {
    values(tokens, state, false).0
}

pub(super) fn projected_values_checked(
    tokens: &[TokenWithSpan],
    state: &mut BodyState,
) -> (Vec<Expr>, bool) {
    values(tokens, state, true)
}

fn values(
    tokens: &[TokenWithSpan],
    state: &mut BodyState,
    projected_only: bool,
) -> (Vec<Expr>, bool) {
    let normalized = super::ranges::normalize(tokens);
    let located: Vec<_> = normalized
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    let bare: Vec<_> = located.iter().map(|token| &token.token).collect();
    let mut ranges = ValueRanges::default();
    value_ranges(&bare, 0, &mut ranges, state);
    let mut all_parsed = !ranges.depth_exceeded;
    let mut exprs = Vec::new();
    let chain = ranges.ordinary.into_iter().filter(|_| !projected_only);
    for range in chain.chain(ranges.procedure) {
        let owned = located[range].iter().map(|t| (*t).clone()).collect();
        match assignment::parse_value(owned) {
            Some(expr) => exprs.push(expr),
            None => all_parsed = false,
        }
    }
    (exprs, all_parsed)
}

fn value_ranges(code: &[&Token], origin: usize, ranges: &mut ValueRanges, state: &mut BodyState) {
    if state.control_depth < super::MAX_CONTROL_DEPTH {
        state.control_depth += 1;
        collect_ranges(code, origin, ranges, state);
        state.control_depth -= 1;
    } else {
        ranges.depth_exceeded = true;
    }
}

fn collect_ranges(code: &[&Token], origin: usize, ranges: &mut ValueRanges, state: &mut BodyState) {
    let body = unlabeled(code);
    let offset = origin + code.len() - body.len();
    let Some((first, tail)) = body.split_first() else {
        return;
    };
    if word(first, "DECLARE") {
        let rest = super::wrapper::after_declares(tail);
        let rest_offset = offset + 1 + (tail.len() - rest.len());
        if rest.first().is_some_and(|token| word(token, "BEGIN")) {
            value_ranges(rest, rest_offset, ranges, state);
        } else {
            state.declarations = true;
            if let Some(at) = declaration_value(rest) {
                ranges.procedure.push(rest_offset + at..offset + body.len());
            }
        }
    } else if word(first, "BEGIN") {
        state.declarations = false;
        value_ranges(tail, offset + 1, ranges, state);
    } else if word(first, "END") {
        state.declarations = false;
    } else if state.declarations {
        if let Some(at) = declaration_value(body) {
            ranges.procedure.push(offset + at..offset + body.len());
        }
    } else if let Some(at) = assignment::target_end(body) {
        if body[..at]
            .iter()
            .any(|token| matches!(token, Token::LBracket))
        {
            ranges.procedure.push(offset..offset + at);
        }
        ranges.procedure.push(offset + at + 1..offset + body.len());
    } else if ["ELSE", "LOOP", "EXCEPTION"]
        .iter()
        .any(|name| word(first, name))
    {
        ranges.looped |= word(first, "LOOP");
        value_ranges(tail, offset + 1, ranges, state);
    } else if word(first, "CASE") {
        if let Some(at) = boundary(body, "WHEN") {
            if at > 1 {
                ranges.procedure.push(offset + 1..offset + at);
            }
            value_ranges(&body[at..], offset + at, ranges, state);
        }
    } else if ["IF", "ELSIF", "ELSEIF", "WHEN"]
        .iter()
        .any(|name| word(first, name))
    {
        control_ranges(body, offset, "THEN", ranges, state);
    } else if ["FOR", "WHILE", "FOREACH"]
        .iter()
        .any(|name| word(first, name))
    {
        ranges.looped = true;
        control_ranges(body, offset, "LOOP", ranges, state);
    } else if word(first, "EXIT") || word(first, "CONTINUE") {
        if let Some(at) = boundary(body, "WHEN") {
            ranges.procedure.push(offset + at + 1..offset + body.len());
        }
    } else if word(first, "RAISE") {
        raise_values(body, offset, &mut ranges.procedure);
    } else if word(first, "ASSERT") {
        append_parts(tail, offset + 1, &mut ranges.procedure, Some);
    } else if word(first, "OPEN") {
        open_values(body, offset, &mut ranges.procedure);
    } else if let Some(start) = execute_start(body) {
        execute_values(&body[start..], offset + start, &mut ranges.ordinary);
    } else if word(first, "FETCH") || word(first, "MOVE") {
        let multiple = word(first, "MOVE");
        let source = if multiple {
            Some(tail)
        } else {
            super::commands::fetch_into(tail).map(|into| &tail[..into])
        };
        if let Some((start, count)) =
            source.and_then(|source| super::commands::cursor_count(source, multiple))
        {
            let start = offset + 1 + start;
            ranges.procedure.push(start..start + count.len());
        }
    }
}

fn control_ranges(
    body: &[&Token],
    offset: usize,
    boundary_word: &str,
    ranges: &mut ValueRanges,
    state: &mut BodyState,
) {
    let Some(at) = boundary(body, boundary_word) else {
        return;
    };
    if word(body[0], "WHEN") {
        append_parts(&body[1..at], offset + 1, &mut ranges.procedure, Some);
    } else if word(body[0], "WHILE") {
        ranges.procedure.push(offset + 1..offset + at);
    } else if ["IF", "ELSIF", "ELSEIF"]
        .iter()
        .any(|name| word(body[0], name))
    {
        if ranges.looped {
            ranges.procedure.push(offset + 1..offset + at);
        } else {
            ranges.ordinary.push(offset + 1..offset + at);
        }
    } else if word(body[0], "FOR") {
        ranges.procedure.extend(integer_bounds(&body[..at], offset));
        if let Some(start) = boundary(&body[..at], "IN").map(|at| at + 1) {
            let source = &body[start..at];
            if source.first().is_some_and(|token| word(token, "EXECUTE")) {
                execute_values(source, offset + start, &mut ranges.ordinary);
            } else if matches!(source, [Token::LParen, .., Token::RParen]) {
                ranges.ordinary.push(offset + start..offset + at);
            } else {
                cursor_arguments(source, offset + start, &mut ranges.procedure);
            }
        }
    } else if word(body[0], "FOREACH") {
        if let Some(start) = super::commands::foreach_array_start(&body[..at]) {
            ranges.procedure.push(offset + start..offset + at);
        }
    }
    value_ranges(&body[at + 1..], offset + at + 1, ranges, state);
}

fn declaration_value(body: &[&Token]) -> Option<usize> {
    declaration::matches(body).then_some(())?;
    Some(declaration::initializer(body.get(1..)?)? + 2)
}
