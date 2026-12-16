use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyOp {
    Eq,
    Range,
}

pub(super) fn split_top_level_and(expression: &str) -> Vec<&str> {
    let expression = strip_outer_parens(expression);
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
                clauses.push(piece);
                i += "AND".len();
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    let tail = expression[start..].trim();
    if !tail.is_empty() || start != 0 {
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
    let (name, kind) = operands(trimmed)?;
    if !identifier(name.strip_prefix('#').unwrap_or(name)) {
        return None;
    }
    let (attr, unresolved) = resolve_attr(name, attribute_names);
    Some((attr, kind, unresolved))
}

// Consume the complete operand. An operator after a placeholder cannot be
// part of its value, even when the first comparison uses the correct key.
fn operands(clause: &str) -> Option<(&str, KeyOp)> {
    if let Some(inner) = strip_begins_with(clause) {
        let (name, value) = inner.split_once(',')?;
        return value_token(value.trim()).then_some((name.trim(), KeyOp::Range));
    }
    if let Some(i) = (0..clause.len()).find(|&i| is_word_at(clause.as_bytes(), i, "BETWEEN")) {
        let mut bounds = clause[i + "BETWEEN".len()..].split_ascii_whitespace();
        let valid = value_token(bounds.next()?)
            && bounds.next()?.eq_ignore_ascii_case("AND")
            && value_token(bounds.next()?)
            && bounds.next().is_none();
        return valid.then_some((clause[..i].trim(), KeyOp::Range));
    }
    let i = clause.find(['<', '>', '='])?;
    let lhs = clause[..i].trim();
    let tail = &clause[i..];
    let op = ["<=", ">=", "<", ">", "="]
        .into_iter()
        .find(|op| tail.starts_with(op))?;
    let rhs = tail[op.len()..].trim();
    let kind = if op == "=" { KeyOp::Eq } else { KeyOp::Range };
    let (name, value) = if lhs.starts_with(':') {
        (rhs, lhs)
    } else {
        (lhs, rhs)
    };
    value_token(value).then_some((name, kind))
}

fn value_token(value: &str) -> bool {
    value.strip_prefix(':').is_some_and(identifier)
}

fn identifier(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn strip_outer_parens(s: &str) -> &str {
    let mut cur = s.trim();
    while cur.starts_with('(') && cur.ends_with(')') && cur.len() >= 2 {
        let inner = &cur[1..cur.len() - 1];
        // Separate parenthesized clauses do not share an outer pair.
        let mut depth = 0_i32;
        if inner.bytes().all(|b| {
            depth += i32::from(b == b'(') - i32::from(b == b')');
            depth >= 0
        }) && depth == 0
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

fn resolve_attr(raw: &str, attribute_names: &BTreeMap<String, String>) -> (String, bool) {
    let token = raw.trim();
    match attribute_names.get(token) {
        Some(mapped) => (mapped.clone(), false),
        None => (token.to_owned(), token.starts_with('#')),
    }
}
