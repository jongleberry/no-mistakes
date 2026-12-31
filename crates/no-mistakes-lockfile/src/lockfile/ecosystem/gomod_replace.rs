use super::GoModError;
use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;

/// Local `replace` targets extracted from one `go.mod` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoModLocalReplaces {
    pub targets: Vec<String>,
    pub has_unreadable_replace: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ParsedReplacement {
    Remote,
    Local(String),
    UnreadableLocal,
}

/// Parses one `go.mod` `replace` body (after stripping the `replace` keyword and comment).
pub(super) fn parse_replacement(line: &str) -> Result<ParsedReplacement, GoModError> {
    static REPLACEMENT: OnceLock<Regex> = OnceLock::new();
    let regex = REPLACEMENT.get_or_init(|| {
        let atom = r#""(?:[^"\\]|\\.)*"|`[^`]*`|[^\s"`()\[\]{},]+"#;
        let operands = format!(r"({atom})(?:\s+({atom}))?");
        Regex::new(&format!(r"^{operands}\s+=>\s+{operands}$")).expect("Go module replacement")
    });
    let parts = regex.captures(line).ok_or(GoModError)?;
    if parts
        .iter()
        .skip(1)
        .flatten()
        .any(|part| part.as_str() == "=>")
    {
        return Err(GoModError);
    }
    if parts.get(4).is_some() {
        return Ok(ParsedReplacement::Remote);
    }
    let raw = parts.get(3).ok_or(GoModError)?.as_str();
    let Some(target) = decode_target(raw) else {
        return Ok(ParsedReplacement::UnreadableLocal);
    };
    Ok(if is_local_replace_path(&target) {
        ParsedReplacement::Local(target)
    } else {
        ParsedReplacement::Remote
    })
}

pub(super) fn record_replacement(
    line: &str,
    out: Option<&mut GoModLocalReplaces>,
) -> Result<(), GoModError> {
    let parsed = parse_replacement(line)?;
    if let Some(replaces) = out {
        match parsed {
            ParsedReplacement::Local(target) => replaces.targets.push(target),
            ParsedReplacement::UnreadableLocal => replaces.has_unreadable_replace = true,
            ParsedReplacement::Remote => {}
        }
    }
    Ok(())
}

fn decode_target(raw: &str) -> Option<String> {
    if raw.starts_with('"') {
        return decode_go_quoted(raw);
    }
    if let Some(inner) = raw
        .strip_prefix('`')
        .and_then(|rest| rest.strip_suffix('`'))
    {
        return Some(inner.to_string());
    }
    Some(raw.to_string())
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
                let first = esc.to_digit(8)?;
                let second = chars.next()?.to_digit(8)?;
                let third = chars.next()?.to_digit(8)?;
                let val = first * 64 + second * 8 + third;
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

fn is_local_replace_path(target: &str) -> bool {
    target == "."
        || target == ".."
        || target.starts_with("./")
        || target.starts_with("../")
        || target.starts_with(".\\")
        || target.starts_with("..\\")
        || Path::new(target).is_absolute()
}

#[cfg(test)]
#[path = "gomod_replace_tests.rs"]
mod tests;
