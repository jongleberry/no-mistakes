//! Go `replace` / `use` path decoding shared by config and lockfile parsers.

use std::path::Path;

/// Returns whether a decoded Go `replace` target points at a local directory path.
pub fn is_local_replace_path(target: &str) -> bool {
    target == "."
        || target == ".."
        || target.starts_with("./")
        || target.starts_with("../")
        || target.starts_with(".\\")
        || target.starts_with("..\\")
        || Path::new(target).is_absolute()
}

/// Decodes an unquoted, backtick-raw, or double-quoted Go string path operand.
/// Returns `None` when a double-quoted literal contains an invalid escape or non-UTF-8 bytes.
pub fn decode_go_path(raw: &str) -> Option<String> {
    if raw.starts_with('"') {
        return decode_go_quoted(raw);
    }
    if let Some(inner) = raw
        .strip_prefix('`')
        .and_then(|rest| rest.strip_suffix('`'))
    {
        return Some(inner.to_owned());
    }
    Some(raw.to_owned())
}

fn decode_go_quoted(raw: &str) -> Option<String> {
    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    let mut chars = inner.chars().peekable();
    let mut out = Vec::with_capacity(inner.len());
    while let Some(ch) = chars.next() {
        if ch == '"' || ch == '\n' {
            return None;
        }
        if ch != '\\' {
            push_char_utf8(&mut out, ch);
            continue;
        }
        let esc = chars.next()?;
        match esc {
            'a' => out.push(0x07),
            'b' => out.push(0x08),
            'f' => out.push(0x0c),
            'n' => out.push(b'\n'),
            'r' => out.push(b'\r'),
            't' => out.push(b'\t'),
            'v' => out.push(0x0b),
            '\\' => out.push(b'\\'),
            '"' => out.push(b'"'),
            'x' => out.push(parse_radix(&mut chars, 2, 16)? as u8),
            'u' => push_char_utf8(&mut out, char::from_u32(parse_radix(&mut chars, 4, 16)?)?),
            'U' => push_char_utf8(&mut out, char::from_u32(parse_radix(&mut chars, 8, 16)?)?),
            '0'..='7' => {
                let val = esc.to_digit(8)? * 64
                    + chars.next()?.to_digit(8)? * 8
                    + chars.next()?.to_digit(8)?;
                if val > 0xff {
                    return None;
                }
                out.push(val as u8);
            }
            _ => return None,
        }
    }
    String::from_utf8(out).ok()
}

fn parse_radix(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    count: usize,
    radix: u32,
) -> Option<u32> {
    let mut val = 0u32;
    for _ in 0..count {
        val = val * radix + chars.next()?.to_digit(radix)?;
    }
    Some(val)
}

fn push_char_utf8(out: &mut Vec<u8>, ch: char) {
    let mut buf = [0u8; 4];
    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
}

#[cfg(test)]
#[path = "go_path_tests.rs"]
mod tests;
