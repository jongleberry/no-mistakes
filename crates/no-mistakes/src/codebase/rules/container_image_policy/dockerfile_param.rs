use super::dockerfile_expand::{
    eval_var_expr_depth, push_bounded, ArgScope, ArgValue, ExpandError, MAX_EXPANDED_BYTES,
};
use std::borrow::Cow;

pub(super) fn strip_line_continuations(raw: &str) -> Cow<'_, str> {
    if !raw.contains('\\') || !raw.contains('\n') {
        return Cow::Borrowed(raw);
    }
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            let mut j = i + 1;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'\n' {
                i = j + 1;
                while let Some((line, _)) = raw[i..].split_once('\n') {
                    let body = line.trim_start();
                    if !body.is_empty() && !body.starts_with('#') {
                        break;
                    }
                    i += line.len() + 1;
                }
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Cow::Owned(out)
}

const AUTO_BUILD_ARGS: &[&str] = &[
    "TARGETPLATFORM", "TARGETOS", "TARGETOSVERSION", "TARGETARCH", "TARGETVARIANT",
    "BUILDPLATFORM", "BUILDOS", "BUILDOSVERSION", "BUILDARCH", "BUILDVARIANT", "TARGETSTAGE",
];

pub(super) fn auto_build_args() -> ArgScope {
    AUTO_BUILD_ARGS
        .iter()
        .map(|&name| (name.to_owned(), ArgValue::Unresolved(name.to_owned())))
        .collect()
}

pub(super) fn unescape_single(raw: &str) -> String {
    raw.strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .unwrap_or(raw)
        .replace("\\'", "'")
        .replace("\\\\", "\\")
}

pub(super) fn expand_param_value(
    raw: &str,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
) -> Result<String, ExpandError> {
    let raw = strip_line_continuations(raw);
    let raw = raw.as_ref();
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        if raw.len() > MAX_EXPANDED_BYTES {
            return Err(ExpandError::BudgetExceeded);
        }
        return Ok(unescape_single(raw));
    }
    let double_quoted = raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"');
    let body = if double_quoted { &raw[1..raw.len() - 1] } else { raw };
    expand_word_depth(body, double_quoted, primary, fallback, 0)
}

pub(super) fn expand_word_depth(
    body: &str,
    double_quoted: bool,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
    depth: usize,
) -> Result<String, ExpandError> {
    let (mut out, bytes, mut index, mut in_dq) = (String::new(), body.as_bytes(), 0, double_quoted);
    while index < bytes.len() {
        if !double_quoted && !in_dq && bytes[index] == b'\'' {
            let Some(rel_end) = body[index + 1..].find('\'') else {
                return Err(ExpandError::Unresolved(body.to_owned()));
            };
            push_bounded(&mut out, &body[index + 1..index + 1 + rel_end])?;
            index += rel_end + 2;
            continue;
        }
        if !double_quoted && bytes[index] == b'"' {
            in_dq = !in_dq;
            index += 1;
            continue;
        }
        if in_dq
            && bytes[index] == b'\\'
            && matches!(bytes.get(index + 1), Some(b'"' | b'\\' | b'$'))
        {
            push_bounded(&mut out, &body[index + 1..index + 2])?;
            index += 2;
            continue;
        }
        if bytes[index] != b'$' {
            let ch = body[index..].chars().next().unwrap_or_default();
            push_bounded(&mut out, &body[index..index + ch.len_utf8()])?;
            index += ch.len_utf8();
            continue;
        }
        if bytes.get(index + 1) == Some(&b'{') {
            let Some(close) = matching_brace(&bytes[index + 2..]) else {
                return Err(ExpandError::Unresolved(body[index..].to_owned()));
            };
            let val = eval_var_expr_depth(
                &body[index + 2..index + 2 + close],
                primary,
                fallback,
                depth,
            )?;
            push_bounded(&mut out, &val)?;
            index += close + 3;
            continue;
        }
        let start = index + 1;
        let mut end = start;
        while end < bytes.len()
            && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
            && (end > start || !bytes[end].is_ascii_digit())
        {
            end += 1;
        }
        if end == start {
            push_bounded(&mut out, "$")?;
            index += 1;
        } else {
            let val = eval_var_expr_depth(&body[start..end], primary, fallback, depth)?;
            push_bounded(&mut out, &val)?;
            index = end;
        }
    }
    if in_dq && !double_quoted {
        return Err(ExpandError::Unresolved(body.to_owned()));
    }
    Ok(out)
}

pub(super) fn matching_brace(bytes: &[u8]) -> Option<usize> {
    let mut quotes = Vec::new();
    let (mut index, mut quote) = (0, None);
    while let Some(&byte) = bytes.get(index) {
        let next = bytes.get(index + 1).copied();
        match (quote, byte) {
            (Some(b'\''), b'\'') | (Some(b'"'), b'"') => quote = None,
            (Some(b'\''), _) => {}
            (None, b'\'' | b'"') => quote = Some(byte),
            (None, b'\\') => return None,
            (Some(b'"'), b'\\') if matches!(next, Some(b'"' | b'\\' | b'$')) => index += 1,
            (_, b'$') if next == Some(b'{') => {
                quotes.push(quote.take());
                index += 1;
            }
            (None, b'}') => match quotes.pop() {
                Some(parent) => quote = parent,
                None => return Some(index),
            },
            _ => {}
        }
        index += 1;
    }
    None
}

pub(super) fn split_param_registry_port(seg: &str) -> Option<(&str, &str, &str)> {
    let (mut rest_idx, bytes) = (0, seg.as_bytes());
    while let Some(rel) = seg[rest_idx..].find(":$") {
        let (dollar, after) = (rest_idx + rel + 1, rest_idx + rel + 2);
        let expr_end = if bytes.get(after) == Some(&b'{') {
            matching_brace(&bytes[after + 1..]).map(|close| after + 2 + close)
        } else {
            let ident = bytes[after..].iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count();
            (ident > 0 && !bytes[after].is_ascii_digit()).then_some(after + ident)
        };
        if let Some(end) = expr_end.filter(|&end| bytes.get(end) == Some(&b'/')) {
            return Some((&seg[..dollar], &seg[dollar..end], &seg[end..]));
        }
        rest_idx = after;
    }
    None
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
