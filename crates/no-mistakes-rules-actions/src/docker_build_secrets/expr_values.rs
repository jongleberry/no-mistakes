//! Whether an expression passes a value on or only tests it.

use super::options::CompiledOptions;
use super::secret_expr::{scan_expressions, SecretExpr};

/// Whether the value of `text` carries a secret, not just a test of one.
pub(super) fn passes_secret(text: &str, options: &CompiledOptions) -> bool {
    scan_expressions(text, "secrets", true)
        .iter()
        .any(|expr| match expr {
            SecretExpr::Static(name) => options.matches_secret_ref(name),
            SecretExpr::Dynamic => options.report_secret_expressions,
            SecretExpr::Unclosed => false,
        })
}

/// `text` names a secret or a variable and passes none of them on.
pub(super) fn only_tests_values(text: &str) -> bool {
    let count = |values_only| {
        scan_expressions(text, "secrets", values_only).len()
            + scan_expressions(text, "env", values_only).len()
    };
    count(false) > 0 && count(true) == 0
}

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
