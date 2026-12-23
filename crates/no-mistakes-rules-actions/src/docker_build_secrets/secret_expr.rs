use super::options::CompiledOptions;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SecretExpr {
    Static(String),
    Dynamic,
    Unclosed,
}

pub(crate) fn scan_secret_expressions(text: &str) -> Vec<SecretExpr> {
    scan_expressions(text, "secrets")
}

pub(crate) fn env_references(text: &str) -> Vec<String> {
    scan_expressions(text, "env")
        .into_iter()
        .filter_map(|expr| match expr {
            SecretExpr::Static(name) => Some(name),
            SecretExpr::Dynamic | SecretExpr::Unclosed => None,
        })
        .collect()
}

fn scan_expressions(text: &str, context: &str) -> Vec<SecretExpr> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(rel) = text[at..].find("${{") {
        let inner = at + rel + 3;
        let Some(end) = expr_close(&text[inner..]) else {
            found.push(SecretExpr::Unclosed);
            break;
        };
        collect_expr_tokens(&text[inner..inner + end], context, &mut found);
        at = inner + end + 2;
    }
    found
}

fn collect_expr_tokens(expr: &str, context: &str, out: &mut Vec<SecretExpr>) {
    let b = expr.as_bytes();
    let mut idx = 0;
    while idx < b.len() {
        if matches!(b[idx], b'\'' | b'"') {
            idx = skip_quoted(b, idx);
        } else if is_context_keyword(b, idx, context.as_bytes()) {
            idx += context.len();
            match read_selector(expr, &mut idx) {
                Some(name) => out.push(SecretExpr::Static(name)),
                None => out.push(SecretExpr::Dynamic),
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

/// Mask closed `${{ ... }}` spans with `_` (preserving newlines) so bash parsers see valid words.
pub(crate) fn mask_github_expressions(text: &str) -> Option<String> {
    if !text.contains("${{") {
        return Some(text.to_owned());
    }
    let mut out = text.as_bytes().to_vec();
    let mut at = 0;
    while let Some(rel) = text[at..].find("${{") {
        let start = at + rel;
        let end = expr_close(&text[start + 3..])?;
        let close = start + 3 + end + 2;
        for byte in &mut out[start..close] {
            if *byte != b'\n' {
                *byte = b'_';
            }
        }
        at = close;
    }
    String::from_utf8(out).ok()
}

fn expr_close(body: &str) -> Option<usize> {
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
