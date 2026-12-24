//! Whether an expression passes a value on or only tests it.

/// The reference at `expr[start..end]` is compared or negated, so the
/// expression yields a boolean for it and not its value.
pub(super) fn only_tested(expr: &str, start: usize, end: usize) -> bool {
    let grouping = |c: char, paren: char| c.is_whitespace() || c == paren;
    let before = expr[..start].trim_end_matches(|c| grouping(c, '('));
    let after = expr[end..].trim_start_matches(|c| grouping(c, ')'));
    ["==", "!=", "<=", ">=", "<", ">", "!"]
        .iter()
        .any(|operator| before.ends_with(operator))
        || ["==", "!=", "<", ">"]
            .iter()
            .any(|operator| after.starts_with(operator))
}
