//! Token-aware scanning helpers for JSDoc type normalization.

pub(super) fn has_margin_star(source: &str, byte_offset: usize) -> bool {
    let prefix = &source[..byte_offset.min(source.len())];
    let line_start = prefix.rfind('\n').map_or(0, |idx| idx + 1);
    prefix[line_start..].contains('*')
}

/// Strip a single leading JSDoc `*` margin from continuation lines only.
/// Line 0 is never stripped so `@import * as ns from "..."` stays intact.
pub(super) fn strip_jsdoc_continuation_stars(raw: &str, strip_margin: bool) -> String {
    let mut out = String::with_capacity(raw.len());
    for (idx, line) in raw.split('\n').enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        if idx > 0 && strip_margin {
            let trimmed = line.trim_start_matches([' ', '\t']);
            if let Some(rest) = trimmed.strip_prefix('*') {
                out.push_str(rest);
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

/// True only when `text` contains an `import(...)` type expression outside
/// quoted string or template literals (never `{ importName: string }`).
pub(super) fn contains_import_type(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"' | b'`') {
            i = skip_quoted(bytes, i);
            continue;
        }
        if bytes[i..].starts_with(b"import")
            && (i == 0 || !is_ident(bytes[i - 1]))
            && (i + 6 >= bytes.len() || !is_ident(bytes[i + 6]))
        {
            let mut j = i + 6;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes.get(j) == Some(&b'(') {
                return true;
            }
        }
        i += 1;
    }
    false
}

pub(super) fn split_top_level_colon(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"' | b'`') {
            i = skip_quoted(bytes, i);
            continue;
        }
        match bytes[i] {
            b'(' | b'<' | b'[' | b'{' => depth += 1,
            b')' | b'>' | b']' | b'}' => depth = depth.saturating_sub(1),
            b':' if depth == 0 => return Some((&s[..i], &s[i + 1..])),
            _ => {}
        }
        i += 1;
    }
    None
}

pub(super) fn split_top_level_commas(s: &str) -> Vec<&str> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"' | b'`') {
            i = skip_quoted(bytes, i);
            continue;
        }
        match bytes[i] {
            b'(' | b'<' | b'[' | b'{' => depth += 1,
            b')' | b'>' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&s[start..]);
    out
}

pub(super) fn find_matching_paren(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"' | b'`') {
            i = skip_quoted(bytes, i);
            continue;
        }
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

pub(super) fn find_return_end(bytes: &[u8], start: usize) -> usize {
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"' | b'`') {
            i = skip_quoted(bytes, i);
            continue;
        }
        match bytes[i] {
            b'(' | b'<' | b'[' | b'{' => depth += 1,
            b')' | b'>' | b']' | b'}' => {
                if depth == 0 {
                    return i;
                }
                depth -= 1;
            }
            b',' if depth == 0 => return i,
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

pub(super) fn is_standalone_type_end(bytes: &[u8], mut i: usize) -> bool {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i >= bytes.len()
        || matches!(
            bytes[i],
            b')' | b',' | b'>' | b'}' | b'|' | b'&' | b']' | b';'
        )
}

pub(super) fn skip_quoted(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

pub(super) fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}
