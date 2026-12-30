//! JSDoc comment-margin stripping and `import(` offset discovery.
//!
//! All JavaScript/TypeScript import and type syntax parsing is delegated to
//! `oxc`. This module only strips leading JSDoc `*` continuation margins and
//! locates unquoted `import(` starts (and `<` type-argument boundaries) inside
//! tag payloads so `collector.rs` can feed each fragment directly to `oxc`.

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

/// Byte offsets of every word-bounded `import(` outside string/template literals.
pub(super) fn find_import_type_offsets(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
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
                out.push(i);
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// True when an unbraced type tag begins with an `import(...)` type expression
/// (optionally preceded by `?`, `!`, `...`, or `typeof`).
pub(super) fn starts_with_unbraced_import_type(text: &str) -> bool {
    let mut s = text.trim_start();
    loop {
        if let Some(rest) = s.strip_prefix("...") {
            s = rest.trim_start();
        } else if let Some(rest) = s.strip_prefix(['?', '!']) {
            s = rest.trim_start();
        } else if let Some(rest) = s
            .strip_prefix("typeof")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            s = rest.trim_start();
        } else {
            break;
        }
    }
    let Some(rest) = s.strip_prefix("import") else {
        return false;
    };
    rest.trim_start().starts_with('(')
}

pub(super) fn first_unquoted_angle(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"' | b'`') {
            i = skip_quoted(bytes, i);
            continue;
        }
        if bytes[i] == b'<' {
            return Some(i);
        }
        i += 1;
    }
    None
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
