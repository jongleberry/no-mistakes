use super::options::CompiledOptions;
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SecretExpr {
    Static(String),
    Dynamic,
    Unclosed,
}

fn secret_token_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?i)(?:^|[^A-Za-z0-9_.-])secrets(?:\s*(?:\.\s*([A-Za-z_][A-Za-z0-9_]*)|\[\s*'([^']+)'\s*\]))?(?:$|[^A-Za-z0-9_])"#,
        )
        .expect("valid secret token regex")
    })
}

pub(crate) fn scan_secret_expressions(text: &str) -> Vec<SecretExpr> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(rel) = text[at..].find("${{") {
        let inner = at + rel + 3;
        let Some(end) = expr_close(&text[inner..]) else {
            found.push(SecretExpr::Unclosed);
            break;
        };
        let stripped = strip_string_literals(&text[inner..inner + end]);
        for caps in secret_token_regex().captures_iter(&stripped) {
            if let Some(name) = caps.get(1).or_else(|| caps.get(2)) {
                found.push(SecretExpr::Static(name.as_str().to_owned()));
            } else {
                found.push(SecretExpr::Dynamic);
            }
        }
        at = inner + end + 2;
    }
    found
}

/// Replace non-secret quoted string contents with spaces while keeping `secrets['...']` intact.
fn strip_string_literals(expr: &str) -> String {
    let bytes = expr.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            let end = skip_quoted(bytes, i);
            out.push(b' ');
            out.extend(std::iter::repeat_n(b' ', end.saturating_sub(i + 1)));
            i = end;
        } else if b == b'\'' {
            let prev_is_bracket = bytes[..i]
                .iter()
                .rposition(|c| !c.is_ascii_whitespace())
                .is_some_and(|p| bytes[p] == b'[');
            let end = skip_quoted(bytes, i);
            if prev_is_bracket {
                out.extend_from_slice(&bytes[i..end]);
            } else {
                out.extend(std::iter::repeat_n(b' ', end - i));
            }
            i = end;
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| expr.to_owned())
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
