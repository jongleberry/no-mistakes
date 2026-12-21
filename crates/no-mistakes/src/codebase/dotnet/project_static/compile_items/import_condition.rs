pub(super) fn condition_guards_missing_import(
    condition: &str,
    raw_project: &str,
    expanded_project: &str,
) -> bool {
    let trimmed = strip_outer_parens(condition.trim());
    if trimmed.is_empty() || split_top_level_keyword(trimmed, "or").len() > 1 {
        return false;
    }
    split_top_level_keyword(trimmed, "and")
        .into_iter()
        .any(|part| {
            let part = strip_outer_parens(part.trim());
            part.eq_ignore_ascii_case("false")
                || is_exists_guard(part, raw_project, expanded_project)
                || is_non_empty_guard(part, raw_project, expanded_project)
        })
}

fn is_exists_guard(expr: &str, raw_project: &str, expanded_project: &str) -> bool {
    let Some(rest) = strip_prefix_ascii(expr, "exists") else {
        return false;
    };
    let rest = rest.trim_start();
    let Some(inner) = rest.strip_prefix('(').and_then(|s| s.strip_suffix(')')) else {
        return false;
    };
    if !parens_balanced_inside(inner) {
        return false;
    }
    matches_project(unquote(inner.trim()), raw_project, expanded_project)
}

fn is_non_empty_guard(expr: &str, raw_project: &str, expanded_project: &str) -> bool {
    let Some((lhs, rhs)) = split_top_level_not_equal(expr) else {
        return false;
    };
    let lhs = unquote(lhs.trim());
    let rhs = unquote(rhs.trim());
    (lhs.is_empty() && matches_project(rhs, raw_project, expanded_project))
        || (rhs.is_empty() && matches_project(lhs, raw_project, expanded_project))
}

fn matches_project(candidate: &str, raw_project: &str, expanded_project: &str) -> bool {
    let candidate = candidate.trim();
    !candidate.is_empty()
        && (candidate.eq_ignore_ascii_case(raw_project.trim())
            || candidate.eq_ignore_ascii_case(expanded_project.trim()))
}

fn unquote(raw: &str) -> &str {
    for quote in ['\'', '"'] {
        if let Some(inner) = raw.strip_prefix(quote).and_then(|s| s.strip_suffix(quote)) {
            return inner.trim();
        }
    }
    raw
}

fn strip_outer_parens(mut s: &str) -> &str {
    while let Some(inner) = s.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        if !parens_balanced_inside(inner) {
            break;
        }
        s = inner.trim();
    }
    s
}

fn parens_balanced_inside(input: &str) -> bool {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut expr_depth = 0usize;
    let bytes = input.as_bytes();
    let mut idx = 0;
    while idx < bytes.len() {
        step_scanner(bytes, &mut idx, &mut depth, &mut quote, &mut expr_depth);
        if depth == usize::MAX {
            return false;
        }
    }
    depth == 0 && expr_depth == 0 && quote.is_none()
}

fn split_top_level_keyword<'a>(input: &'a str, keyword: &str) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let bytes = input.as_bytes();
    let kw_bytes = keyword.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut expr_depth = 0usize;
    let mut start = 0usize;
    let mut idx = 0usize;
    while idx < bytes.len() {
        if depth == 0 && expr_depth == 0 && quote.is_none() {
            let end = idx + kw_bytes.len();
            if bytes
                .get(idx..end)
                .is_some_and(|slice| slice.eq_ignore_ascii_case(kw_bytes))
            {
                let before_ok = idx == 0 || is_word_boundary(bytes[idx - 1]);
                let after_ok = bytes.get(end).is_none_or(|b| is_word_boundary(*b));
                if before_ok && after_ok {
                    parts.push(input[start..idx].trim());
                    idx = end;
                    start = idx;
                    continue;
                }
            }
        }
        step_scanner(bytes, &mut idx, &mut depth, &mut quote, &mut expr_depth);
    }
    parts.push(input[start..].trim());
    parts
}

fn split_top_level_not_equal(input: &str) -> Option<(&str, &str)> {
    let bytes = input.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut expr_depth = 0usize;
    let mut idx = 0usize;
    while idx < bytes.len() {
        if depth == 0
            && expr_depth == 0
            && quote.is_none()
            && bytes.get(idx..idx + 2) == Some(b"!=")
        {
            return Some((&input[..idx], &input[idx + 2..]));
        }
        step_scanner(bytes, &mut idx, &mut depth, &mut quote, &mut expr_depth);
    }
    None
}

fn step_scanner(
    bytes: &[u8],
    idx: &mut usize,
    depth: &mut usize,
    quote: &mut Option<char>,
    expr_depth: &mut usize,
) {
    let b = bytes[*idx];
    if *expr_depth > 0 {
        match b {
            b'(' => *expr_depth += 1,
            b')' => *expr_depth -= 1,
            _ => {}
        }
        *idx += 1;
        return;
    }
    if b == b'$' && bytes.get(*idx + 1) == Some(&b'(') {
        *expr_depth = 1;
        *idx += 2;
        return;
    }
    if let Some(q) = *quote {
        if b == q as u8 {
            *quote = None;
        }
        *idx += 1;
        return;
    }
    match b {
        b'\'' | b'"' => *quote = Some(b as char),
        b'(' => *depth += 1,
        b')' => *depth = depth.checked_sub(1).unwrap_or(usize::MAX),
        _ => {}
    }
    *idx += 1;
}

fn is_word_boundary(byte: u8) -> bool {
    byte.is_ascii_whitespace() || matches!(byte, b'(' | b')')
}

fn strip_prefix_ascii<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let head = input.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then_some(&input[prefix.len()..])
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "import_condition_tests.rs"]
mod tests;
