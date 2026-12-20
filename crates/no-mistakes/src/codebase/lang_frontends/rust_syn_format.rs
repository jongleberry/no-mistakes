pub(super) fn extract_format_captures(raw: &str, base_line: u32) -> Vec<(String, u32)> {
    let decoded = decode_str_literal(raw);
    let mut captures = Vec::new();
    let mut i = 0;
    while i < decoded.len() {
        if decoded[i].0 == '{' {
            if decoded.get(i + 1).map(|(c, _)| *c) == Some('{') {
                i += 2;
                continue;
            }
            let start = i + 1;
            let mut end = start;
            while end < decoded.len() && decoded[end].0 != '}' && decoded[end].0 != ':' {
                end += 1;
            }
            if end < decoded.len() {
                let candidate: String = decoded[start..end].iter().map(|(c, _)| *c).collect();
                if is_valid_ident(&candidate) {
                    captures.push((candidate, base_line + decoded[start].1));
                }
            }
            i = end;
        }
        i += 1;
    }
    captures
}

fn decode_str_literal(raw: &str) -> Vec<(char, u32)> {
    let normalized = raw.replace("\r\n", "\n");
    if normalized.starts_with('r') {
        let Some(open) = normalized.find('"') else {
            return Vec::new();
        };
        let hashes = open - 1;
        let close = normalized.len().saturating_sub(1 + hashes);
        return decode_inner(normalized.get(open + 1..close).unwrap_or_default(), false);
    }
    let Some(close) = normalized.rfind('"').filter(|&idx| idx > 0) else {
        return Vec::new();
    };
    decode_inner(&normalized[1..close], true)
}

fn decode_inner(inner: &str, cooked: bool) -> Vec<(char, u32)> {
    let mut out = Vec::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    let mut line_offset = 0u32;
    while let Some(ch) = chars.next() {
        if ch == '\n' {
            out.push(('\n', line_offset));
            line_offset += 1;
        } else if cooked && ch == '\\' {
            decode_escape(&mut chars, &mut line_offset, &mut out);
        } else {
            out.push((ch, line_offset));
        }
    }
    out
}

fn decode_escape(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    line_offset: &mut u32,
    out: &mut Vec<(char, u32)>,
) {
    match chars.next() {
        Some('x') => {
            let hex: String = chars.take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                out.push((char::from(byte), *line_offset));
            }
        }
        Some('u') if chars.next() == Some('{') => {
            let hex: String = chars
                .by_ref()
                .take_while(|&c| c != '}')
                .filter(|&c| c != '_')
                .collect();
            if let Some(decoded) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                out.push((decoded, *line_offset));
            }
        }
        Some('\n') => {
            *line_offset += 1;
            while let Some(&w) = chars.peek() {
                if matches!(w, ' ' | '\t' | '\n' | '\r') {
                    chars.next();
                    if w == '\n' {
                        *line_offset += 1;
                    }
                } else {
                    break;
                }
            }
        }
        Some(other) => {
            if let Some(ch) = simple_escape(other) {
                out.push((ch, *line_offset));
            }
        }
        None => {}
    }
}

fn simple_escape(ch: char) -> Option<char> {
    match ch {
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        '\\' => Some('\\'),
        '0' => Some('\0'),
        '\'' => Some('\''),
        '"' => Some('"'),
        _ => None,
    }
}

fn is_valid_ident(candidate: &str) -> bool {
    let mut chars = candidate.chars();
    matches!(chars.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

#[cfg(test)]
#[path = "rust_syn_format_tests.rs"]
mod tests;
