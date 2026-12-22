use crate::codebase::glob_normalize;
use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GlobSyntax {
    /// Proven equivalent between `globset` (`literal_separator(true)`) and Jest (`dot: true`).
    PlainGlob,
    /// Proven extglob (`?(`, `*(`, `+(`, `@(`) or `(a|b)` group; compiles to full-path `Regex`.
    Extglob,
    /// Unproven syntax (`!(...)`, nesting, ranges, negated/POSIX classes, `\`, `$`, `^`, `#`, etc.).
    Unsupported,
}

pub(super) fn is_applicable_jest_negation(inner: &str) -> bool {
    // Jest matches testMatch against full absolute file paths and only expands
    // `<rootDir>` at index 0 (not after `!`), so relative paths, `!<rootDir>/`,
    // and trailing directory slashes match nothing in Jest.
    !inner.ends_with('/') && (inner == "**" || inner.starts_with("**/"))
}

pub(super) fn classify_glob_syntax(pattern: &str) -> GlobSyntax {
    if pattern.is_empty() || pattern.starts_with('#') {
        return GlobSyntax::Unsupported;
    }
    let mut has_extglob = false;
    for segment in pattern.split('/') {
        match classify_segment(segment) {
            GlobSyntax::PlainGlob => {}
            GlobSyntax::Extglob => has_extglob = true,
            GlobSyntax::Unsupported => return GlobSyntax::Unsupported,
        }
    }
    if has_extglob {
        GlobSyntax::Extglob
    } else {
        GlobSyntax::PlainGlob
    }
}

fn classify_segment(segment: &str) -> GlobSyntax {
    if segment.is_empty() {
        return GlobSyntax::Unsupported;
    }
    if segment == "**" {
        return GlobSyntax::PlainGlob;
    }
    if segment.contains("**") {
        return GlobSyntax::Unsupported;
    }
    let bytes = segment.as_bytes();
    let mut i = 0;
    let mut has_extglob = false;
    while i < bytes.len() {
        match bytes[i] {
            b'?' | b'*' | b'+' | b'@' if bytes.get(i + 1) == Some(&b'(') => {
                let Some(next) = scan_simple_extglob(bytes, i + 1, false) else {
                    return GlobSyntax::Unsupported;
                };
                has_extglob = true;
                i = next;
            }
            b'(' => {
                let Some(next) = scan_simple_extglob(bytes, i, true) else {
                    return GlobSyntax::Unsupported;
                };
                has_extglob = true;
                i = next;
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' | b'*' | b'?' => i += 1,
            b'{' => {
                let Some(next) = scan_simple_brace(bytes, i) else {
                    return GlobSyntax::Unsupported;
                };
                i = next;
            }
            b'[' => {
                let Some(next) = scan_simple_class(bytes, i) else {
                    return GlobSyntax::Unsupported;
                };
                i = next;
            }
            _ => return GlobSyntax::Unsupported,
        }
    }
    if has_extglob {
        GlobSyntax::Extglob
    } else {
        GlobSyntax::PlainGlob
    }
}

pub(super) fn scan_simple_extglob(
    bytes: &[u8],
    open_paren: usize,
    require_pipe: bool,
) -> Option<usize> {
    let mut i = open_paren + 1;
    let mut pipes = 0usize;
    let mut item_len = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b')' => {
                let valid = item_len > 0 && (!require_pipe || pipes > 0);
                return valid.then_some(i + 1);
            }
            b'|' => {
                if item_len == 0 {
                    return None;
                }
                pipes += 1;
                item_len = 0;
                i += 1;
            }
            b'*' if bytes.get(i + 1) == Some(&b'*') => return None,
            b'?' | b'*' | b'+' | b'@' if bytes.get(i + 1) == Some(&b'(') => return None,
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' | b'*' | b'?' => {
                item_len += 1;
                i += 1;
            }
            b'[' => {
                let next = scan_simple_class(bytes, i)?;
                item_len += next - i;
                i = next;
            }
            _ => return None,
        }
    }
    None
}

pub(super) fn scan_simple_brace(bytes: &[u8], start: usize) -> Option<usize> {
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

pub(super) fn scan_simple_class(bytes: &[u8], start: usize) -> Option<usize> {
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
