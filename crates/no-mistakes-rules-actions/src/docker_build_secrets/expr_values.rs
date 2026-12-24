//! Whether an expression passes a value on or only tests it.

use super::flag_value::is_test_function;
use super::options::CompiledOptions;
use super::secret_expr::{scan_expressions, skip_quoted, SecretExpr};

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

/// The reference at `expr[start..end]` only decides the result: it is
/// compared, negated, on the left of `&&` or inside a test function.
pub(super) fn only_tested(expr: &str, start: usize, end: usize) -> bool {
    let grouping = |c: char, paren: char| c.is_whitespace() || c == paren;
    let before = expr[..start].trim_end_matches(|c| grouping(c, '('));
    let after = expr[end..].trim_start_matches(|c| grouping(c, ')'));
    ["==", "!=", "<=", ">=", "<", ">", "!"]
        .iter()
        .any(|operator| before.ends_with(operator))
        || ["==", "!=", "<", ">", "&&"]
            .iter()
            .any(|operator| after.starts_with(operator))
        || inside_test_call(expr, start)
}

fn inside_test_call(expr: &str, at: usize) -> bool {
    let bytes = expr.as_bytes();
    let mut calls = Vec::new();
    let mut index = 0;
    while index < at {
        match bytes[index] {
            b'\'' => {
                index = skip_quoted(bytes, index);
                continue;
            }
            b'(' => {
                let head = expr[..index].trim_end();
                let name = head.rsplit(|c: char| !c.is_ascii_alphanumeric()).next();
                calls.push(name.is_some_and(is_test_function));
            }
            b')' => {
                calls.pop();
            }
            _ => {}
        }
        index += 1;
    }
    calls.contains(&true)
}
