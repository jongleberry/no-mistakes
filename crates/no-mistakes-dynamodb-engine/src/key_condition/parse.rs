use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyOp {
    Eq,
    Range,
}

pub(super) fn split_top_level_and(expression: &str) -> Vec<&str> {
    let bytes = expression.as_bytes();
    let mut clauses = Vec::new();
    let mut start = 0;
    let mut i = 0;
    let mut depth = 0usize;
    let mut between_pending_and = false;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            _ if depth == 0 && is_word_at(bytes, i, "BETWEEN") => {
                between_pending_and = true;
                i += "BETWEEN".len();
                continue;
            }
            _ if depth == 0 && is_word_at(bytes, i, "AND") => {
                if between_pending_and {
                    between_pending_and = false;
                    i += "AND".len();
                    continue;
                }
                let piece = expression[start..i].trim();
                if !piece.is_empty() {
                    clauses.push(piece);
                }
                i += "AND".len();
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    let tail = expression[start..].trim();
    if !tail.is_empty() {
        clauses.push(tail);
    }
    clauses
}

fn is_word_at(bytes: &[u8], idx: usize, word: &str) -> bool {
    let w = word.as_bytes();
    if idx + w.len() > bytes.len() {
        return false;
    }
    let prev_ok = idx == 0 || !is_ident_char(bytes[idx - 1]);
    let next_ok = idx + w.len() == bytes.len() || !is_ident_char(bytes[idx + w.len()]);
    prev_ok && next_ok && bytes[idx..idx + w.len()].eq_ignore_ascii_case(w)
}

fn is_ident_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'#' || byte == b':'
}

pub(super) fn parse_clause_attr_and_op(
    clause: &str,
    attribute_names: &BTreeMap<String, String>,
) -> Option<(String, KeyOp, bool)> {
    let trimmed = strip_outer_parens(clause.trim());
    if let Some(inner) = strip_begins_with(trimmed) {
        let (attr_raw, _) = inner.split_once(',')?;
        let (attr, unresolved) = resolve_attr(attr_raw.trim(), attribute_names);
        return Some((attr, KeyOp::Range, unresolved));
    }
    let bytes = trimmed.as_bytes();
    for i in 0..bytes.len() {
        if is_word_at(bytes, i, "BETWEEN") {
            let attr_raw = trimmed[..i].trim();
            if attr_raw.is_empty() {
                return None;
            }
            let (attr, unresolved) = resolve_attr(attr_raw, attribute_names);
            return Some((attr, KeyOp::Range, unresolved));
        }
    }
    for (op, kind) in [
        ("<=", KeyOp::Range),
        (">=", KeyOp::Range),
        ("<", KeyOp::Range),
        (">", KeyOp::Range),
        ("=", KeyOp::Eq),
    ] {
        if let Some((lhs, rhs)) = trimmed.split_once(op) {
            let lhs = lhs.trim();
            let rhs = rhs.trim();
            if lhs.is_empty() || rhs.is_empty() {
                return None;
            }
            let (attr, unresolved) = if lhs.starts_with(':') && !rhs.starts_with(':') {
                resolve_attr(rhs, attribute_names)
            } else {
                resolve_attr(lhs, attribute_names)
            };
            return Some((attr, kind, unresolved));
        }
    }
    None
}

fn strip_outer_parens(s: &str) -> &str {
    let mut cur = s.trim();
    while cur.starts_with('(') && cur.ends_with(')') && cur.len() >= 2 {
        let inner = &cur[1..cur.len() - 1];
        if inner.chars().filter(|&c| c == '(').count()
            == inner.chars().filter(|&c| c == ')').count()
        {
            cur = inner.trim();
        } else {
            break;
        }
    }
    cur
}

fn strip_begins_with(s: &str) -> Option<&str> {
    let prefix = "begins_with";
    if !s
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    {
        return None;
    }
    let rest = s[prefix.len()..].trim_start();
    rest.strip_prefix('(')?.strip_suffix(')')
}

fn is_alias_token(token: &str) -> bool {
    token.starts_with('#')
        && token.len() > 1
        && token[1..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn resolve_attr(raw: &str, attribute_names: &BTreeMap<String, String>) -> (String, bool) {
    let token = raw.trim();
    match attribute_names.get(token) {
        Some(mapped) => (mapped.clone(), false),
        None => (token.to_owned(), is_alias_token(token)),
    }
}
