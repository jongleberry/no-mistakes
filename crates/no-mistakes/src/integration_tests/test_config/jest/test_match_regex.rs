use super::mapper::slash_path;
use super::test_match::resolve_root_dir_relative;
use super::test_match_syntax::{scan_simple_brace, scan_simple_class, scan_simple_extglob};
use regex::Regex;
use std::path::Path;

/// Compiles a proven Jest `testMatch` pattern (including extglobs `?(`, `*(`,
/// `+(`, `@(` and bare `(a|b)` groups) into an anchored full-path `Regex`
/// matching Jest's `micromatch(..., { dot: true })` against normalized slash
/// paths with the leading `/` stripped.
pub(super) fn compile_full_path_regex(
    effective_root_dir: &Path,
    is_negated: bool,
    inner: &str,
) -> Option<Regex> {
    let regex_body = if !is_negated {
        if inner == "<rootDir>" {
            let base = slash_path(effective_root_dir);
            regex::escape(base.trim_start_matches('/'))
        } else if let Some(rest) = inner.strip_prefix("<rootDir>/") {
            let (base, tail) = resolve_root_dir_relative(effective_root_dir, rest);
            let base_slash = slash_path(&base);
            let base_trimmed = base_slash.trim_start_matches('/');
            let tail_re = glob_pattern_to_regex(tail)?;
            if base_trimmed.is_empty() {
                tail_re
            } else {
                format!("{}/{tail_re}", regex::escape(base_trimmed))
            }
        } else {
            glob_pattern_to_regex(inner)?
        }
    } else {
        glob_pattern_to_regex(inner)?
    };
    Regex::new(&format!("^{regex_body}$")).ok()
}

fn glob_pattern_to_regex(pattern: &str) -> Option<String> {
    let mut segments = Vec::new();
    for segment in pattern.split('/') {
        if segment.is_empty() {
            return None;
        }
        if segment == "**" && segments.last().copied() == Some("**") {
            continue;
        }
        segments.push(segment);
    }
    if segments.as_slice() == ["**"] {
        return Some(".*".to_string());
    }
    let mut out = String::new();
    for (i, segment) in segments.iter().enumerate() {
        if *segment == "**" {
            if i == 0 {
                out.push_str("(?:[^/]+/)*");
            } else if i + 1 == segments.len() {
                out.push_str("/.*");
            } else {
                out.push_str("/(?:[^/]+/)*");
            }
        } else {
            if i > 0 && segments[i - 1] != "**" {
                out.push('/');
            }
            append_segment_regex(segment, &mut out)?;
        }
    }
    Some(out)
}

fn append_segment_regex(segment: &str, out: &mut String) -> Option<()> {
    let bytes = segment.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'?' | b'*' | b'+' | b'@' if bytes.get(i + 1) == Some(&b'(') => {
                let next = scan_simple_extglob(bytes, i + 1, false)?;
                let inner = std::str::from_utf8(&bytes[i + 2..next - 1]).ok()?;
                append_extglob_regex(Some(bytes[i]), inner, out)?;
                i = next;
            }
            b'(' => {
                let next = scan_simple_extglob(bytes, i, true)?;
                let inner = std::str::from_utf8(&bytes[i + 1..next - 1]).ok()?;
                append_extglob_regex(None, inner, out)?;
                i = next;
            }
            b'{' => {
                let next = scan_simple_brace(bytes, i)?;
                let inner = std::str::from_utf8(&bytes[i + 1..next - 1]).ok()?;
                append_brace_regex(inner, out);
                i = next;
            }
            b'[' => {
                let next = scan_simple_class(bytes, i)?;
                out.push_str(std::str::from_utf8(&bytes[i..next]).ok()?);
                i = next;
            }
            b'*' => {
                out.push_str("[^/]*");
                i += 1;
            }
            b'?' => {
                out.push_str("[^/]");
                i += 1;
            }
            b'.' => {
                out.push_str("\\.");
                i += 1;
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' => {
                out.push(bytes[i] as char);
                i += 1;
            }
            _ => return None,
        }
    }
    Some(())
}

fn append_extglob_regex(prefix: Option<u8>, inner: &str, out: &mut String) -> Option<()> {
    out.push_str("(?:");
    for (idx, alt) in inner.split('|').enumerate() {
        if idx > 0 {
            out.push('|');
        }
        append_extglob_alt(alt, out)?;
    }
    out.push(')');
    match prefix {
        Some(b'?') => out.push('?'),
        Some(b'*') => out.push('*'),
        Some(b'+') => out.push('+'),
        Some(b'@') | None => {}
        _ => return None,
    }
    Some(())
}

fn append_extglob_alt(alt: &str, out: &mut String) -> Option<()> {
    let bytes = alt.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'[' => {
                let next = scan_simple_class(bytes, i)?;
                out.push_str(std::str::from_utf8(&bytes[i..next]).ok()?);
                i = next;
            }
            b'*' => {
                out.push_str("[^/]*");
                i += 1;
            }
            b'?' => {
                out.push_str("[^/]");
                i += 1;
            }
            b'.' => {
                out.push_str("\\.");
                i += 1;
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' => {
                out.push(bytes[i] as char);
                i += 1;
            }
            _ => return None,
        }
    }
    Some(())
}

fn append_brace_regex(inner: &str, out: &mut String) {
    out.push_str("(?:");
    for (idx, item) in inner.split(',').enumerate() {
        if idx > 0 {
            out.push('|');
        }
        for ch in item.chars() {
            match ch {
                '*' => out.push_str("[^/]*"),
                '?' => out.push_str("[^/]"),
                '.' => out.push_str("\\."),
                _ => out.push(ch),
            }
        }
    }
    out.push(')');
}
