use std::ops::Range;

/// Closed `${{ ... }}` byte ranges in `text`, in ascending order.
pub fn closed_github_expression_ranges(text: &str) -> Vec<Range<usize>> {
    if !text.contains("${{") {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut at = 0;
    while let Some(rel) = text[at..].find("${{") {
        let start = at + rel;
        let Some(end) = expr_close(&text[start + 3..]) else {
            break;
        };
        let close = start + 3 + end + 2;
        ranges.push(start..close);
        at = close;
    }
    ranges
}

/// Mask closed `${{ ... }}` spans with `_` (preserving newlines) so bash parsers see valid words.
pub fn mask_github_expressions(text: &str) -> Option<String> {
    if !text.contains("${{") {
        return Some(text.to_owned());
    }
    let mut out = text.as_bytes().to_vec();
    let mut at = 0;
    while let Some(rel) = text[at..].find("${{") {
        let start = at + rel;
        let end = expr_close(&text[start + 3..])?;
        let close = start + 3 + end + 2;
        for byte in &mut out[start..close] {
            if *byte != b'\n' {
                *byte = b'_';
            }
        }
        at = close;
    }
    String::from_utf8(out).ok()
}

/// The offset of the `}}` that closes the expression `body` starts in.
pub fn expr_close(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"') {
            i = skip_quoted(bytes, i);
        } else if bytes.get(i..i + 2) == Some(b"}}") {
            return Some(i);
        } else {
            i += 1;
        }
    }
    None
}

pub fn skip_quoted(bytes: &[u8], start: usize) -> usize {
    let q = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == q {
            if bytes.get(i + 1) == Some(&q) {
                i += 2;
            } else {
                return i + 1;
            }
        } else {
            i += 1;
        }
    }
    bytes.len()
}
