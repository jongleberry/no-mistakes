/// Exposes the text of an ordinary (non-doc) block comment to the line
/// directive grammar by rewriting it as `//` line comments of the same byte
/// length. `output` is the masked copy of `bytes`; `start..end` spans the whole
/// `/* ... */` comment. A continuation line is exposed only when two bytes of
/// whitespace or a `*` leader precede its text, so the rewrite never overwrites
/// comment text; other lines stay masked.
pub(super) fn expose_block_comment(bytes: &[u8], output: &mut [u8], start: usize, end: usize) {
    let closed = end >= start + 4 && bytes[end - 2..end] == *b"*/";
    let body_end = if closed { end - 2 } else { end };
    output[start..start + 2].copy_from_slice(b"//");
    let mut line_start = start + 2;
    let mut first = true;
    while line_start <= body_end {
        let line_end = bytes[line_start..body_end]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(body_end, |offset| line_start + offset);
        if first {
            output[line_start..line_end].copy_from_slice(&bytes[line_start..line_end]);
        } else if let Some(marker) = continuation_marker(bytes, line_start, line_end) {
            output[marker..marker + 2].copy_from_slice(b"//");
            output[marker + 2..line_end].copy_from_slice(&bytes[marker + 2..line_end]);
        }
        first = false;
        line_start = line_end + 1;
    }
    if closed {
        output[body_end..end].copy_from_slice(b"  ");
    }
}

fn continuation_marker(bytes: &[u8], line_start: usize, line_end: usize) -> Option<usize> {
    let mut text = line_start;
    while text < line_end && matches!(bytes[text], b' ' | b'\t' | b'\r') {
        text += 1;
    }
    if bytes.get(text) == Some(&b'*') {
        text += 1;
        while text < line_end && matches!(bytes[text], b' ' | b'\t') {
            text += 1;
        }
    }
    if text >= line_end || text < line_start + 2 {
        return None;
    }
    // Only whitespace and a `*` leader precede the text, so the two bytes
    // before it can carry the `//` marker without overwriting comment text.
    Some(text - 2)
}

pub(super) fn rust_literal_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes[start] == b'r' {
        let hashes = bytes[start + 1..]
            .iter()
            .take_while(|byte| **byte == b'#')
            .count();
        let quote = start + 1 + hashes;
        if bytes.get(quote) == Some(&b'"') {
            let mut end = quote + 1;
            while end < bytes.len() {
                if bytes[end] == b'"'
                    && bytes
                        .get(end + 1..end + 1 + hashes)
                        .is_some_and(|tail| tail.iter().all(|byte| *byte == b'#'))
                {
                    return Some(end + 1 + hashes);
                }
                end += 1;
            }
            return Some(bytes.len());
        }
    }
    let quote = bytes[start];
    if !matches!(quote, b'"' | b'\'') {
        return None;
    }
    // A Rust lifetime has no closing apostrophe after its identifier.
    if quote == b'\''
        && bytes
            .get(start + 1)
            .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_' || *byte >= 128)
    {
        let length = bytes[start + 1..]
            .iter()
            .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_' || **byte >= 128)
            .count();
        if bytes.get(start + 1 + length) != Some(&b'\'') {
            return None;
        }
    }
    let mut end = start + 1;
    while end < bytes.len() {
        if bytes[end] == b'\\' {
            end = (end + 2).min(bytes.len());
        } else if bytes[end] == quote {
            return Some(end + 1);
        } else {
            end += 1;
        }
    }
    Some(bytes.len())
}
