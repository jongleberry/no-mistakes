use super::*;

pub(in super::super) fn for_header(code: &[&Token]) -> bool {
    let Some(into) = code.iter().position(|token| word(token, "IN")) else {
        return false;
    };
    if into < 2
        || !assignment::comma_parts(&code[1..into])
            .is_some_and(|parts| parts.into_iter().all(assignment::target))
    {
        return false;
    }
    let mut source = &code[into + 1..];
    let reverse = source.first().is_some_and(|token| word(token, "REVERSE"));
    if reverse {
        source = &source[1..];
    }
    if source.first().is_some_and(|token| word(token, "EXECUTE"))
        && (static_execute(source) || super::super::sql::matches(source))
    {
        return !reverse;
    }
    if bound_cursor_args(source).is_some() || row_query(source) {
        return !reverse;
    }
    let step = source.iter().position(|token| word(token, "BY"));
    if let Some(at) = step {
        if !assignment::expression(&source[at + 1..]) {
            return false;
        }
        source = &source[..at];
    }
    let Some(range) = source
        .iter()
        .position(|token| super::super::ranges::marker(token))
    else {
        return false;
    };
    assignment::expression(&source[..range]) && assignment::expression(&source[range + 1..])
}

pub(in super::super) fn foreach_header(code: &[&Token]) -> bool {
    foreach_array_start(code).is_some_and(|at| assignment::expression(&code[at..]))
}

pub(in super::super) fn foreach_array_start(code: &[&Token]) -> Option<usize> {
    let into = super::super::boundary(code, "IN")?;
    let slice = super::super::boundary(&code[..into], "SLICE").unwrap_or(into);
    let targets = assignment::comma_parts(&code[1..slice])?;
    (targets.into_iter().all(assignment::target)
        && (slice == into || assignment::expression(&code[slice + 1..into]))
        && code.get(into + 1).is_some_and(|token| word(token, "ARRAY")))
    .then_some(into + 2)
}
