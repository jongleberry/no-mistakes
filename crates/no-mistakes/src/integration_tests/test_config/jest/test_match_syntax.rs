use crate::codebase::glob_normalize;
use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

pub(super) fn is_applicable_jest_negation(inner: &str) -> bool {
    // Jest matches testMatch against full absolute file paths and only expands
    // `<rootDir>` at index 0 (not after `!`), so relative paths, `!<rootDir>/`,
    // and trailing directory slashes match nothing in Jest.
    !inner.ends_with('/') && (inner == "**" || inner.starts_with("**/"))
}

/// Strict allowlist of glob syntax proven equivalent between `globset`
/// (`literal_separator(true)`) and Jest's `micromatch` (`dot: true`):
/// plain path characters (`a-z A-Z 0-9 / . _ -`), `*`, `**` (whole segments
/// only), `?`, simple non-nested `{a,b}` braces, and simple `[a-z0-9]` classes.
/// Anything else (`(`, `)`, `|`, `+`, `@`, `!`, `$`, `^`, quotes, `#`, `\`,
/// brace ranges/nesting, negated/POSIX classes, etc.) is rejected so callers
/// warn and keep the wider selection.
pub(super) fn is_supported_ordered_glob(pattern: &str) -> bool {
    if pattern.is_empty() || pattern.starts_with('#') {
        return false;
    }
    for segment in pattern.split('/') {
        if !is_supported_segment(segment) {
            return false;
        }
    }
    true
}

fn is_supported_segment(segment: &str) -> bool {
    if segment == "**" {
        return true;
    }
    if segment.contains("**") {
        return false;
    }
    let bytes = segment.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' | b'*' | b'?' => i += 1,
            b'{' => {
                let Some(next) = scan_simple_brace(bytes, i) else {
                    return false;
                };
                i = next;
            }
            b'[' => {
                let Some(next) = scan_simple_class(bytes, i) else {
                    return false;
                };
                i = next;
            }
            _ => return false,
        }
    }
    true
}

fn scan_simple_brace(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    let mut commas = 0usize;
    let mut item_len = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'}' => return (commas > 0 && item_len > 0).then_some(i + 1),
            b',' => {
                if item_len == 0 {
                    return None;
                }
                commas += 1;
                item_len = 0;
            }
            b'.' if bytes.get(i + 1) == Some(&b'.') => return None,
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' | b'*' | b'?' => {
                item_len += 1;
            }
            _ => return None,
        }
        i += 1;
    }
    None
}

fn scan_simple_class(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    let mut len = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b']' => return (len > 0).then_some(i + 1),
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => len += 1,
            b'-' if len > 0 && bytes.get(i + 1).is_some_and(u8::is_ascii_alphanumeric) => {
                len += 1;
            }
            _ => return None,
        }
        i += 1;
    }
    None
}

pub(super) fn glob_escape_literal(value: &str) -> String {
    value
        .chars()
        .flat_map(|ch| {
            if matches!(ch, '*' | '?' | '[' | ']' | '{' | '}' | '\\') {
                vec!['\\', ch]
            } else {
                vec![ch]
            }
        })
        .collect()
}

pub(super) fn build_literal_separator_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(
            GlobBuilder::new(&glob_normalize::normalize(pattern))
                .literal_separator(true)
                .build()?,
        );
    }
    Ok(builder.build()?)
}
