use super::super::super::lex::child_substitution_len;

pub(super) fn expression(raw: &str, mut i: usize) -> Option<&str> {
    let bytes = raw.as_bytes();
    if bytes.get(i) != Some(&b':')
        || matches!(bytes.get(i + 1), None | Some(b'-' | b'=' | b'+' | b'?'))
    {
        return None;
    }
    i += 1;
    let start = i;
    let mut depth = 1usize;
    while i < bytes.len() && depth > 0 {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if matches!(bytes[i], b'$' | b'`') {
            if let Some(len) = child_substitution_len(&raw[i..]) {
                i += len;
                continue;
            }
        }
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
        return None;
    }
    Some(&raw[start..i])
}
