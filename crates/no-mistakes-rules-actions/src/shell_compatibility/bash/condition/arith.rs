use super::super::super::lex::{
    assignment, child_substitution_len, command_words, identifier, skip_ansi_quote_bytes, Word,
};
use super::super::super::read_targets::targets;
use super::super::assign::single_word;
use std::ops::Range;

pub(super) fn scan_subscript_writes(
    words: &[Word<'_>],
    on_write: &mut dyn FnMut(Option<&str>),
    mut scan: impl FnMut(&str, &mut dyn FnMut(Option<&str>)),
) {
    let mut cmd = command_words(words).peekable();
    while let Some(word) = cmd.peek() {
        if let Some(sub) = assignment_subscript(word.raw) {
            scan(sub, on_write);
            cmd.next();
        } else if assignment(word.raw).is_some() {
            cmd.next();
        } else {
            break;
        }
    }
    let Some(first) = cmd.next() else { return };
    if matches!(
        first.raw,
        "declare" | "typeset" | "local" | "readonly" | "export"
    ) {
        for word in cmd {
            let unquoted = single_word(word.raw);
            let raw = unquoted.as_deref().unwrap_or(word.raw);
            if let Some(sub) = assignment_subscript(raw) {
                scan(sub, on_write);
            }
        }
    } else if first.raw == "read" {
        if let Some(read) = targets(words) {
            for subscript in read.subscripts {
                scan(&subscript, on_write);
                scan_inline_arith_writes(&subscript, &[], on_write, &mut scan);
            }
        }
    } else if first.raw == "unset" {
        for word in cmd {
            if let Some(unquoted) = single_word(word.raw) {
                if let Some(sub) = indexed_subscript(&unquoted) {
                    scan(sub, on_write);
                    scan_inline_arith_writes(sub, &[], on_write, &mut scan);
                }
            }
        }
    }
}

pub(super) fn closing_bracket(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &b) in bytes.iter().enumerate().skip(open) {
        if b == b'[' {
            depth += 1;
        } else if b == b']' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn assignment_subscript(raw: &str) -> Option<&str> {
    let open = raw.find('[')?;
    if !identifier(&raw[..open]) {
        return None;
    }
    let close = closing_bracket(raw.as_bytes(), open)?;
    let rest = &raw[close + 1..];
    (rest.starts_with('=') || rest.starts_with("+="))
        .then(|| indexed_subscript(&raw[..=close]))
        .flatten()
}

pub(super) fn indexed_subscript(raw: &str) -> Option<&str> {
    let (name, sub) = raw.strip_suffix(']')?.split_once('[')?;
    (identifier(name) && !sub.is_empty()).then_some(sub)
}

pub(super) fn scan_inline_arith_writes(
    raw: &str,
    comment_ranges: &[Range<usize>],
    on_write: &mut dyn FnMut(Option<&str>),
    mut scan: impl FnMut(&str, &mut dyn FnMut(Option<&str>)),
) {
    scan_inline_arith_writes_with_offsets(
        raw,
        comment_ranges,
        &mut |_, name| on_write(name),
        |offset, expr, on_write| scan(expr, &mut |name| on_write(offset, name)),
    );
}

pub(super) fn scan_inline_arith_writes_with_offsets(
    raw: &str,
    comment_ranges: &[Range<usize>],
    on_write: &mut dyn FnMut(usize, Option<&str>),
    mut scan: impl FnMut(usize, &str, &mut dyn FnMut(usize, Option<&str>)),
) {
    let bytes = raw.as_bytes();
    let (mut i, mut double_quoted, mut comment_idx) = (0, false, 0);
    while i < bytes.len() {
        while comment_ranges.get(comment_idx).is_some_and(|r| r.end <= i) {
            comment_idx += 1;
        }
        if let Some(r) = comment_ranges.get(comment_idx).filter(|r| i >= r.start) {
            i = r.end;
            continue;
        }
        match bytes[i] {
            b'\\' => i += 2,
            b'\'' if !double_quoted => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'\'' {
                    i += 1;
                }
                i += 1;
            }
            b'"' => {
                double_quoted = !double_quoted;
                i += 1;
            }
            b'$' if !double_quoted && bytes.get(i + 1) == Some(&b'\'') => {
                i = skip_ansi_quote_bytes(bytes, i);
            }
            b'$' if bytes.get(i..i + 3) == Some(b"$((") => {
                let offset = i;
                let after = &raw[i + 3..];
                let Some(end) = matching_arith_end(after) else {
                    break;
                };
                scan(offset, &after[..end], on_write);
                i += 3 + end + 2;
            }
            b'$' if bytes.get(i + 1) == Some(&b'{') => {
                let offset = i;
                i += 2;
                let prefix = bytes.get(i).copied();
                let has_prefix = matches!(prefix, Some(b'#' | b'!'));
                let special = matches!(prefix, Some(b'@' | b'*'));
                if has_prefix || special {
                    i += 1;
                }
                let start = i;
                while bytes
                    .get(i)
                    .is_some_and(|&b| b == b'_' || b.is_ascii_alphanumeric())
                {
                    i += 1;
                }
                let name = &raw[start..i];
                let named = identifier(name);
                if named && bytes.get(i) == Some(&b'[') {
                    if let Some(close) = closing_bracket(bytes, i) {
                        scan(offset, &raw[i + 1..close], on_write);
                        i = close + 1;
                    }
                }
                if prefix != Some(b'#') && (special || !name.is_empty()) {
                    if let Some(expr) = super::substring::expression(raw, i) {
                        scan(offset, expr, on_write);
                    }
                }
                if !has_prefix && named && is_parameter_assignment(&bytes[i..]) {
                    on_write(offset, Some(name));
                }
            }
            b'`' | b'$' => i += child_substitution_len(&raw[i..]).unwrap_or(1),
            _ => i += 1,
        }
    }
}

pub(super) fn is_parameter_assignment(suffix: &[u8]) -> bool {
    suffix.starts_with(b":=") || suffix.starts_with(b"=")
}

pub(super) fn matching_arith_end(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut depth = 0usize;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'$' | b'`' => {
                index += child_substitution_len(&body[index..]).unwrap_or(1);
                continue;
            }
            b'(' => depth += 1,
            b')' if depth == 0 => return (bytes.get(index + 1) == Some(&b')')).then_some(index),
            b')' => depth -= 1,
            _ => {}
        }
        index += 1;
    }
    None
}
