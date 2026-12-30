//! Rewrite JSDoc-only type constructs (`T=`, `...T`, `*`, `?T`, `!T`, `.<`,
//! and Closure `function(...)`) into parseable TypeScript type syntax.
use super::scan::{
    find_matching_paren, find_return_end, is_ident, is_standalone_type_end, skip_quoted,
    split_top_level_colon, split_top_level_commas,
};

pub(super) fn normalize_jsdoc_type(raw: &str) -> String {
    let s = strip_outer_jsdoc_modifiers(raw);
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 16);
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"' | b'`') {
            let end = skip_quoted(bytes, i);
            out.push_str(&s[i..end]);
            i = end;
            continue;
        }
        if bytes[i] == b'.' && bytes.get(i + 1) == Some(&b'<') {
            out.push('<');
            i += 2;
            continue;
        }
        if let Some((rendered, next)) = try_rewrite_closure_fn(s, i) {
            out.push_str(&rendered);
            i = next;
            continue;
        }
        i = normalize_jsdoc_char(s, i, &mut out);
    }
    out
}

fn strip_outer_jsdoc_modifiers(raw: &str) -> &str {
    let mut s = raw.trim();
    loop {
        if let Some(rest) = s.strip_prefix("...") {
            s = rest.trim_start();
        } else if let Some(rest) = s.strip_prefix(['?', '!']) {
            s = rest.trim_start();
        } else if let Some(rest) = s.strip_suffix('=') {
            s = rest.trim_end();
        } else {
            return s;
        }
    }
}

fn try_rewrite_closure_fn(s: &str, i: usize) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    if !bytes[i..].starts_with(b"function") || (i > 0 && is_ident(bytes[i - 1])) {
        return None;
    }
    let mut j = i + 8;
    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
        j += 1;
    }
    (bytes.get(j) == Some(&b'(')).then(|| rewrite_function(s, j))?
}

fn normalize_jsdoc_char(s: &str, i: usize, out: &mut String) -> usize {
    let bytes = s.as_bytes();
    match bytes[i] {
        b'*' => out.push_str("any"),
        b'!' if bytes.get(i + 1) != Some(&b'=') => {}
        b'?' if is_standalone_type_end(bytes, i + 1) => out.push_str("unknown"),
        b'?' => {}
        b'=' if bytes.get(i + 1) != Some(&b'>')
            && bytes.get(i + 1) != Some(&b'=')
            && is_standalone_type_end(bytes, i + 1) => {}
        _ => {
            let ch = s[i..].chars().next().unwrap();
            out.push(ch);
            return i + ch.len_utf8();
        }
    }
    i + 1
}

fn rewrite_function(s: &str, open_paren: usize) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let close = find_matching_paren(bytes, open_paren)?;
    let params_raw = &s[open_paren + 1..close];
    let mut rendered_params = Vec::new();
    for (idx, part) in split_top_level_commas(params_raw).into_iter().enumerate() {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let is_rest = p.starts_with("...");
        let p = p.strip_prefix("...").unwrap_or(p).trim();
        let (name, ty_raw) = split_param(p, idx);
        let ty = normalize_jsdoc_type(ty_raw);
        let param_name = if is_rest && name.starts_with("_p") {
            format!("_p{idx}")
        } else {
            name
        };
        rendered_params.push(format!("{param_name}: {ty}"));
    }
    let mut next = close + 1;
    let mut j = next;
    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
        j += 1;
    }
    let ret = if bytes.get(j) == Some(&b':') {
        let ret_start = j + 1;
        let ret_end = find_return_end(bytes, ret_start);
        next = ret_end;
        normalize_jsdoc_type(&s[ret_start..ret_end])
    } else {
        "any".to_owned()
    };
    Some((format!("(({}) => {ret})", rendered_params.join(", ")), next))
}

fn split_param(param: &str, idx: usize) -> (String, &str) {
    if let Some((head, tail)) = split_top_level_colon(param) {
        let name = head.trim();
        if !name.is_empty() && name.bytes().all(is_ident) {
            let safe = if name == "new" {
                "_new".to_owned()
            } else {
                name.to_owned()
            };
            return (safe, tail);
        }
    }
    (format!("_p{idx}"), param)
}
