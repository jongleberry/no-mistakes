pub(crate) fn code_without_comment(trimmed: &str) -> &str {
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(next) = skip_elixir_token(bytes, i) {
            i = next;
            continue;
        }
        if bytes[i] == b'#' {
            return trimmed[..i].trim_end();
        }
        i += 1;
    }
    trimmed
}

pub(super) fn delim_delta(code: &str) -> i32 {
    let bytes = code.as_bytes();
    let mut delta = 0i32;
    let mut i = 0;
    while i < bytes.len() {
        if let Some(next) = skip_elixir_token(bytes, i) {
            i = next;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' | b'{' => delta += 1,
            b')' | b']' | b'}' => delta -= 1,
            _ => {}
        }
        i += 1;
    }
    delta
}

fn skip_elixir_token(bytes: &[u8], i: usize) -> Option<usize> {
    match bytes[i] {
        b'"' | b'\'' => Some(skip_quoted(bytes, i)),
        b'~' => skip_sigil(bytes, i),
        b'?' => skip_char_literal(bytes, i),
        _ => None,
    }
}

fn skip_quoted(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'#' && bytes.get(i + 1) == Some(&b'{') {
            i = skip_interpolation(bytes, i + 2);
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn skip_interpolation(bytes: &[u8], start: usize) -> usize {
    let mut depth = 1usize;
    let mut i = start;
    while i < bytes.len() && depth > 0 {
        if let Some(next) = skip_elixir_token(bytes, i) {
            i = next;
            continue;
        }
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    i
}

fn skip_char_literal(bytes: &[u8], i: usize) -> Option<usize> {
    let prev_is_ident = i
        .checked_sub(1)
        .is_some_and(|p| bytes[p].is_ascii_alphanumeric() || bytes[p] == b'_');
    if prev_is_ident {
        return None;
    }
    let next = *bytes.get(i + 1)?;
    if next == b'\\' {
        Some((i + 3).min(bytes.len()))
    } else if !next.is_ascii_whitespace() {
        Some(i + 2)
    } else {
        None
    }
}

fn skip_sigil(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    let first = *bytes.get(i)?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let escapes = first.is_ascii_lowercase();
    i += 1;
    if !escapes {
        while bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            i += 1;
        }
    }
    let close = match *bytes.get(i)? {
        b'(' => b')',
        b'[' => b']',
        b'{' => b'}',
        b'<' => b'>',
        b @ (b'/' | b'|' | b'"' | b'\'') => b,
        _ => return None,
    };
    i += 1;
    while i < bytes.len() {
        if escapes && bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if escapes && bytes[i] == b'#' && bytes.get(i + 1) == Some(&b'{') {
            i = skip_interpolation(bytes, i + 2);
            continue;
        }
        if bytes[i] == close {
            return Some(i + 1);
        }
        i += 1;
    }
    Some(bytes.len())
}
