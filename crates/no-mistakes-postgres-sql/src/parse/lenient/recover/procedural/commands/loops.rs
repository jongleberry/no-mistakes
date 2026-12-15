use super::{
    assignment, bound_cursor_args, cursor_reference_len, row_query_projection, static_execute,
    word, Token,
};

pub(in super::super) fn for_header_projection(code: &[&Token]) -> Option<bool> {
    let into = code.iter().position(|token| word(token, "IN"))?;
    let targets = assignment::comma_parts(&code[1..into])?;
    if !targets.iter().all(|target| assignment::target(target)) {
        return None;
    }
    let mut source = &code[into + 1..];
    if bound_cursor_args(source).is_some()
        || cursor_reference_len(source.iter().copied()) == Some(source.len())
    {
        return (targets.len() == 1).then_some(false);
    }
    if let Some(has_relation) = row_query_projection(source) {
        return Some(has_relation);
    }
    if source.first().is_some_and(|token| word(token, "EXECUTE"))
        && (static_execute(source) || super::super::sql::dynamic_format(source))
    {
        return Some(true);
    }
    if source.first().is_some_and(|token| word(token, "REVERSE")) {
        source = &source[1..];
    }
    let step = source.iter().position(|token| word(token, "BY"));
    if let Some(at) = step {
        if !assignment::expression(&source[at + 1..]) {
            return None;
        }
        source = &source[..at];
    }
    let range = source
        .iter()
        .position(|token| super::super::ranges::marker(token))?;
    (assignment::expression(&source[..range]) && assignment::expression(&source[range + 1..]))
        .then_some(false)
}

pub(in super::super) fn foreach_header(code: &[&Token]) -> bool {
    foreach_array_start(code).is_some_and(|at| assignment::expression(&code[at..]))
}

pub(in super::super) fn foreach_array_start(code: &[&Token]) -> Option<usize> {
    let into = super::super::boundary(code, "IN")?;
    let targets = assignment::comma_parts(foreach_targets(&code[1..into]))?;
    (targets.into_iter().all(assignment::target)
        && code.get(into + 1).is_some_and(|token| word(token, "ARRAY")))
    .then_some(into + 2)
}

pub(in super::super) fn foreach_targets<'a>(code: &'a [&'a Token]) -> &'a [&'a Token] {
    match code {
        [targets @ .., slice, Token::Number(count, false)]
            if word(slice, "SLICE")
                && crate::numeric_literal::integer(count)
                    .is_ok_and(|value| i32::try_from(value).is_ok()) =>
        {
            targets
        }
        targets => targets,
    }
}
