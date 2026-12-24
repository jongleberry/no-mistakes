//! Whether a whole value is a test: one `${{ ... }}` that can only yield a
//! boolean or a literal written in it.

use super::secret_expr::{expr_close, skip_quoted};

const COMPARISONS: [&str; 6] = ["==", "!=", "<=", ">=", "<", ">"];

pub(super) fn is_test_value(text: &str) -> bool {
    let text = text.trim().trim_matches('"');
    let Some(body) = text.strip_prefix("${{") else {
        return false;
    };
    expr_close(body).is_some_and(|end| end + 2 == body.len() && yields_flag(&body[..end]))
}

pub(super) fn is_test_function(name: &str) -> bool {
    ["contains", "startsWith", "endsWith"]
        .iter()
        .any(|function| name.eq_ignore_ascii_case(function))
}

/// The result is the last operand of one `&&` chain between `||`: an earlier
/// operand is the result only when it is empty or false.
pub(super) fn yields_flag(expr: &str) -> bool {
    split(expr, &["||"]).into_iter().all(|alternative| {
        split(alternative, &["&&"])
            .last()
            .is_some_and(|result| is_flag(result.trim()))
    })
}

fn is_flag(term: &str) -> bool {
    if term.starts_with('!') || split(term, &COMPARISONS).len() > 1 {
        return true;
    }
    if let Some((name, inner)) = term.strip_suffix(')').and_then(|head| head.split_once('(')) {
        return match name.trim() {
            "" => yields_flag(inner),
            name => is_test_function(name),
        };
    }
    term.starts_with('\'') || term.parse::<f64>().is_ok() || matches!(term, "true" | "false")
}

/// `expr` cut at the operators that are outside strings and parentheses.
fn split<'a>(expr: &'a str, operators: &[&str]) -> Vec<&'a str> {
    let bytes = expr.as_bytes();
    let mut parts = Vec::new();
    let (mut depth, mut from, mut at) = (0usize, 0, 0);
    while at < bytes.len() {
        match bytes[at] {
            b'\'' => {
                at = skip_quoted(bytes, at);
                continue;
            }
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        let operator = operators
            .iter()
            .find(|operator| depth == 0 && bytes[at..].starts_with(operator.as_bytes()));
        if let Some(operator) = operator {
            parts.push(&expr[from..at]);
            at += operator.len();
            from = at;
        } else {
            at += 1;
        }
    }
    parts.push(&expr[from..]);
    parts
}
