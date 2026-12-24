use super::expr_values::only_tested;
pub(crate) use super::mask::mask_github_expressions;
use super::options::CompiledOptions;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SecretExpr {
    Static(String),
    Dynamic,
    Unclosed,
}

pub(crate) fn scan_secret_expressions(text: &str) -> Vec<SecretExpr> {
    scan_expressions(text, "secrets", false)
}

/// The `env.NAME` values an expression in `text` passes on.
pub(crate) fn env_references(text: &str) -> Vec<String> {
    scan_expressions(text, "env", true)
        .into_iter()
        .filter_map(|expr| match expr {
            SecretExpr::Static(name) => Some(name),
            SecretExpr::Dynamic | SecretExpr::Unclosed => None,
        })
        .collect()
}

/// Whether the value of `text` carries a secret, not just a test of one.
pub(crate) fn passes_secret(text: &str, options: &CompiledOptions) -> bool {
    scan_expressions(text, "secrets", true)
        .iter()
        .any(|expr| match expr {
            SecretExpr::Static(name) => options.matches_secret_ref(name),
            SecretExpr::Dynamic => options.report_secret_expressions,
            SecretExpr::Unclosed => false,
        })
}

/// `text` names a secret or a variable and passes none of them on.
pub(crate) fn only_tests_values(text: &str) -> bool {
    let count = |values_only| {
        scan_expressions(text, "secrets", values_only).len()
            + scan_expressions(text, "env", values_only).len()
    };
    count(false) > 0 && count(true) == 0
}

fn scan_expressions(text: &str, context: &str, values_only: bool) -> Vec<SecretExpr> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(rel) = text[at..].find("${{") {
        let inner = at + rel + 3;
        let Some(end) = expr_close(&text[inner..]) else {
            found.push(SecretExpr::Unclosed);
            break;
        };
        let expr = &text[inner..inner + end];
        collect_expr_tokens(expr, context, values_only, &mut found);
        at = inner + end + 2;
    }
    found
}

fn collect_expr_tokens(expr: &str, context: &str, values_only: bool, out: &mut Vec<SecretExpr>) {
    let b = expr.as_bytes();
    let mut idx = 0;
    while idx < b.len() {
        if matches!(b[idx], b'\'' | b'"') {
            idx = skip_quoted(b, idx);
        } else if is_context_keyword(b, idx, context.as_bytes()) {
            let start = idx;
            idx += context.len();
            let name = read_selector(expr, &mut idx);
            if !(values_only && only_tested(expr, start, idx)) {
                out.push(name.map_or(SecretExpr::Dynamic, SecretExpr::Static));
            }
        } else {
            idx += 1;
        }
    }
}

fn is_context_keyword(b: &[u8], idx: usize, context: &[u8]) -> bool {
    let end = idx + context.len();
    let matches_kw = b
        .get(idx..end)
        .is_some_and(|w| w.eq_ignore_ascii_case(context));
    let left_ok = (idx == 0
        || !(b[idx - 1].is_ascii_alphanumeric() || matches!(b[idx - 1], b'_' | b'.' | b'-')))
        && b[..idx]
            .iter()
            .rfind(|c| !c.is_ascii_whitespace())
            .is_none_or(|&prev| prev != b'.');
    let right_ok = !b
        .get(end)
        .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'-'));
    matches_kw && left_ok && right_ok
}

fn read_selector(expr: &str, idx: &mut usize) -> Option<String> {
    let b = expr.as_bytes();
    skip_ws(b, idx);
    match b.get(*idx) {
        Some(&b'.') => {
            *idx += 1;
            skip_ws(b, idx);
            let start = *idx;
            while b
                .get(*idx)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
            {
                *idx += 1;
            }
            (*idx > start).then(|| expr[start..*idx].to_owned())
        }
        Some(&b'[') => {
            let mut cur = *idx + 1;
            skip_ws(b, &mut cur);
            if b.get(cur) != Some(&b'\'') {
                return None;
            }
            let close_q = skip_quoted(b, cur);
            let name = expr.get(cur + 1..close_q.checked_sub(1)?)?;
            cur = close_q;
            skip_ws(b, &mut cur);
            if !name.is_empty() && b.get(cur) == Some(&b']') {
                *idx = cur + 1;
                Some(name.to_owned())
            } else {
                None
            }
        }
        _ => None,
    }
}

fn skip_ws(b: &[u8], idx: &mut usize) {
    while b.get(*idx).is_some_and(u8::is_ascii_whitespace) {
        *idx += 1;
    }
}

pub(super) fn expr_close(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"') {
            i = skip_quoted(bytes, i);
        } else if bytes.get(i..i + 2) == Some(b"}}") {
            return Some(i);
        } else {
            i += 1;
        }
    }
    None
}

fn skip_quoted(bytes: &[u8], start: usize) -> usize {
    let q = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == q {
            if bytes.get(i + 1) == Some(&q) {
                i += 2;
            } else {
                return i + 1;
            }
        } else {
            i += 1;
        }
    }
    bytes.len()
}

pub(crate) fn evaluate_secret_value(
    full_entry: &str,
    arg_name: &str,
    options: &CompiledOptions,
) -> (Option<Option<String>>, bool) {
    let mut unclosed = false;
    let mut matched_secret: Option<Option<String>> = None;
    for expr in scan_secret_expressions(full_entry) {
        match expr {
            SecretExpr::Unclosed => unclosed = true,
            SecretExpr::Static(secret) => {
                if options.matches_secret_ref(&secret) && matched_secret.is_none() {
                    matched_secret = Some(Some(secret));
                }
            }
            SecretExpr::Dynamic => {
                if options.report_secret_expressions && matched_secret.is_none() {
                    matched_secret = Some(None);
                }
            }
        }
    }
    let hit = if let Some(secret) = matched_secret {
        Some(secret)
    } else if options.matches_secret_name(arg_name) {
        Some(None)
    } else {
        None
    };
    (hit, unclosed)
}
