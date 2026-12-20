/// Strips Swift line comments and nested block comments (`/* /* */ */`) while
/// preserving normal, raw (`#"..."#`, `##"..."##`), and multiline (`"""..."""`)
/// string literals so route/endpoint extractors still see literal values.
pub(super) fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            out.push(' ');
            out.push(' ');
            i += 2;
            while i < bytes.len() {
                if bytes[i] == b'\n' {
                    out.push('\n');
                    i += 1;
                    break;
                }
                i = push_blank_char(source, i, &mut out);
            }
            continue;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i = skip_nested_block_comment(source, i, &mut out);
            continue;
        }
        if let Some((hashes, delimiter_len)) = string_open(bytes, i) {
            i = copy_swift_string(source, i, hashes, delimiter_len, &mut out);
            continue;
        }
        let ch = source[i..]
            .chars()
            .next()
            .expect("index is on a UTF-8 char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn push_blank_char(source: &str, i: usize, out: &mut String) -> usize {
    let ch = source[i..]
        .chars()
        .next()
        .expect("index is on a UTF-8 char boundary");
    out.push(' ');
    i + ch.len_utf8()
}

fn skip_nested_block_comment(source: &str, mut i: usize, out: &mut String) -> usize {
    let bytes = source.as_bytes();
    let mut depth = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            out.push_str("  ");
            depth += 1;
            i += 2;
        } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
            out.push_str("  ");
            depth = depth.saturating_sub(1);
            i += 2;
            if depth == 0 {
                return i;
            }
        } else if bytes[i] == b'\n' {
            out.push('\n');
            i += 1;
        } else {
            i = push_blank_char(source, i, out);
        }
    }
    i
}

fn string_open(bytes: &[u8], i: usize) -> Option<(usize, usize)> {
    let hashes = bytes[i..].iter().take_while(|&&b| b == b'#').count();
    let quote = i + hashes;
    if bytes.get(quote) != Some(&b'"') {
        return None;
    }
    let delimiter_len = if bytes.get(quote..quote + 3) == Some(b"\"\"\"") {
        3
    } else {
        1
    };
    Some((hashes, delimiter_len))
}

fn copy_swift_string(
    source: &str,
    start: usize,
    hashes: usize,
    delimiter_len: usize,
    out: &mut String,
) -> usize {
    let bytes = source.as_bytes();
    let open_end = start + hashes + delimiter_len;
    out.push_str(&source[start..open_end]);
    let mut i = open_end;
    while i < bytes.len() {
        if bytes[i] == b'\\'
            && bytes
                .get(i + 1..i + 1 + hashes)
                .is_some_and(|s| s.iter().all(|&b| b == b'#'))
        {
            let esc_end = i + 1 + hashes;
            out.push_str(&source[i..esc_end]);
            i = esc_end;
            if i < bytes.len() {
                let ch = source[i..]
                    .chars()
                    .next()
                    .expect("index is on a UTF-8 char boundary");
                out.push(ch);
                i += ch.len_utf8();
            }
            continue;
        }
        if bytes
            .get(i..i + delimiter_len)
            .is_some_and(|s| s.iter().all(|&b| b == b'"'))
            && bytes
                .get(i + delimiter_len..i + delimiter_len + hashes)
                .is_some_and(|s| s.iter().all(|&b| b == b'#'))
        {
            let close_end = i + delimiter_len + hashes;
            out.push_str(&source[i..close_end]);
            return close_end;
        }
        let ch = source[i..]
            .chars()
            .next()
            .expect("index is on a UTF-8 char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    i
}
