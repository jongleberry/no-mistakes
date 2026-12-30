//! JSDoc comment-margin stripping and `import(` / identifier offset discovery.
//! `oxc` parses TypeScript types, but not Closure/JSDoc-only wrappers
//! (`Array.<T>`, `T=`, `...T`, `function(T=): R`, trailing prose), so this
//! module locates `import(` and fallback identifier offsets outside quotes and
//! flags skipped template interpolations as gaps while all syntax parsing goes
//! through `oxc`.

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

pub(super) struct ImportTypeScan {
    pub(super) offsets: Vec<usize>,
    pub(super) skipped_template_import: bool,
}

/// Byte offsets of every word-bounded `import(` outside string/template literals.
/// Flags when a skipped template literal contains a word-bounded `import(`.
pub(super) fn scan_import_types(text: &str) -> ImportTypeScan {
    let bytes = text.as_bytes();
    let mut offsets = Vec::new();
    let mut skipped_template_import = false;
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"') {
            i = skip_quoted(bytes, i);
        } else if bytes[i] == b'`' {
            let end = skip_quoted(bytes, i);
            skipped_template_import |= contains_import_call(&text[i + 1..end.min(bytes.len())]);
            i = end;
        } else if let Some(after) = match_import_call(bytes, i) {
            offsets.push(i);
            i = after;
        } else {
            i += 1;
        }
    }
    ImportTypeScan {
        offsets,
        skipped_template_import,
    }
}

fn contains_import_call(text: &str) -> bool {
    let bytes = text.as_bytes();
    (0..bytes.len()).any(|i| match_import_call(bytes, i).is_some())
}

fn match_import_call(bytes: &[u8], i: usize) -> Option<usize> {
    if !bytes[i..].starts_with(b"import")
        || (i > 0 && is_ident(bytes[i - 1]))
        || (i + 6 < bytes.len() && is_ident(bytes[i + 6]))
    {
        return None;
    }
    let mut j = i + 6;
    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
        j += 1;
    }
    (bytes.get(j) == Some(&b'(')).then_some(j + 1)
}

pub(super) struct IdentScan {
    pub(super) offsets: Vec<usize>,
    pub(super) skipped_template_ident: bool,
}

/// Byte offsets of word-bounded `ident` outside quoted/template literals,
/// excluding member accesses (`.ident`) and object-type property keys
/// (`{ ident: ... }`, `{ ident?: ... }`).
/// Flags when a skipped template literal contains `${` and `ident`.
pub(super) fn scan_ident_offsets(text: &str, ident: &str) -> IdentScan {
    let (bytes, needle) = (text.as_bytes(), ident.as_bytes());
    let (mut offsets, mut skipped_template_ident, mut i) = (Vec::new(), false, 0);
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"') {
            i = skip_quoted(bytes, i);
        } else if bytes[i] == b'`' {
            let end = skip_quoted(bytes, i);
            let inner = &text[i + 1..end.min(bytes.len())];
            skipped_template_ident |= inner.contains("${")
                && (0..inner.len()).any(|j| match_ident_token(inner.as_bytes(), j, needle, true));
            i = end;
        } else if match_ident_token(bytes, i, needle, false)
            && !is_member_or_property_key(bytes, i, i + needle.len())
        {
            offsets.push(i);
            i += needle.len();
        } else {
            i += 1;
        }
    }
    IdentScan {
        offsets,
        skipped_template_ident,
    }
}

fn match_ident_token(bytes: &[u8], start: usize, needle: &[u8], reject_dot: bool) -> bool {
    let end = start + needle.len();
    !needle.is_empty()
        && bytes[start..].starts_with(needle)
        && (start == 0
            || (!is_ident(bytes[start - 1])
                && !(reject_dot && bytes[start - 1] == b'.' && !bytes[..start].ends_with(b"..."))))
        && (end >= bytes.len() || !is_ident(bytes[end]))
}

fn is_member_or_property_key(bytes: &[u8], start: usize, end: usize) -> bool {
    let mut prev = start;
    while prev > 0 && bytes[prev - 1].is_ascii_whitespace() {
        prev -= 1;
    }
    let prev_byte = prev.checked_sub(1).map(|idx| bytes[idx]);
    if prev_byte == Some(b'.') {
        return !bytes[..prev].ends_with(b"...");
    }
    if !matches!(prev_byte, Some(b'{' | b',' | b';')) {
        return false;
    }
    let mut next = end;
    while next < bytes.len() && bytes[next].is_ascii_whitespace() {
        next += 1;
    }
    if bytes.get(next) == Some(&b'?') {
        next += 1;
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
    }
    bytes.get(next) == Some(&b':')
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
