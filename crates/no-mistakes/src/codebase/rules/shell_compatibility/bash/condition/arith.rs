use super::super::super::lex::{
    assignment, command_words, identifier, skip_ansi_quote_bytes, Word,
};
use super::super::assign::single_word;

pub(super) fn scan_subscript_writes(
    words: &[Word<'_>],
    on_write: &mut dyn FnMut(&str),
    mut scan: impl FnMut(&str, &mut dyn FnMut(&str)),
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
    } else if matches!(first.raw, "unset" | "read") {
        for word in cmd {
            if let Some(unquoted) = single_word(word.raw) {
                if let Some(sub) = indexed_subscript(&unquoted) {
                    scan(sub, on_write);
                    scan_inline_arith_writes(sub, on_write, &mut scan);
                }
            }
        }
    }
}

fn closing_bracket(bytes: &[u8], open: usize) -> Option<usize> {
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
    on_write: &mut dyn FnMut(&str),
    mut scan: impl FnMut(&str, &mut dyn FnMut(&str)),
) {
    let bytes = raw.as_bytes();
    let (mut i, mut double_quoted) = (0, false);
    while i < bytes.len() {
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
                let after = &raw[i + 3..];
                let Some(end) = matching_arith_end(after) else {
                    break;
                };
                scan(&after[..end], on_write);
                i += 3 + end + 2;
            }
            b'$' if bytes.get(i + 1) == Some(&b'{') => {
                i += 2;
                let has_prefix = matches!(bytes.get(i), Some(b'#' | b'!'));
                if has_prefix {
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
                if identifier(name) {
                    if bytes.get(i) == Some(&b'[') {
                        if let Some(close) = closing_bracket(bytes, i) {
                            scan(&raw[i + 1..close], on_write);
                            i = close + 1;
                        }
                    }
                    if !has_prefix
                        && (bytes.get(i) == Some(&b'=') && bytes.get(i + 1) != Some(&b'=')
                            || bytes.get(i..i + 2) == Some(b":="))
                    {
                        on_write(name);
                    }
                }
            }
            _ => i += 1,
        }
    }
}

fn matching_arith_end(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut depth = 0usize;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'(' => depth += 1,
            b')' if depth == 0 => {
                return (bytes.get(index + 1) == Some(&b')')).then_some(index);
            }
            b')' => depth -= 1,
            _ => {}
        }
        index += 1;
    }
    None
}

pub(super) fn collect_substring_vars(raw: &str, mut i: usize, on_ident: &mut dyn FnMut(&str)) {
    let bytes = raw.as_bytes();
    if bytes.get(i) != Some(&b':')
        || matches!(bytes.get(i + 1), None | Some(b'-' | b'=' | b'+' | b'?'))
    {
        return;
    }
    i += 1;
    let start = i;
    let mut depth = 1usize;
    while i < bytes.len() && depth > 0 {
        if bytes[i] == b'{' {
            depth += 1;
        } else if bytes[i] == b'}' {
            depth -= 1;
        }
        if depth > 0 {
            i += 1;
        }
    }
    if depth != 0 {
        return;
    }
    let expr = &raw[start..i];
    let ebytes = expr.as_bytes();
    let mut j = 0;
    while j < ebytes.len() {
        if ebytes[j] == b'_' || ebytes[j].is_ascii_alphabetic() {
            let s = j;
            while j < ebytes.len() && (ebytes[j] == b'_' || ebytes[j].is_ascii_alphanumeric()) {
                j += 1;
            }
            on_ident(&expr[s..j]);
        } else {
            j += 1;
        }
    }
}
