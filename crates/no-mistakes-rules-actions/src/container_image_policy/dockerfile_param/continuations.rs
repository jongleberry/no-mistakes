use std::borrow::Cow;

pub(in crate::container_image_policy) fn strip_line_continuations(raw: &str) -> Cow<'_, str> {
    if !raw.contains('\\') || !raw.contains('\n') {
        return Cow::Borrowed(raw);
    }
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            let mut j = i + 1;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'\n' {
                i = j + 1;
                while let Some((line, _)) = raw[i..].split_once('\n') {
                    let body = line.trim_start();
                    if !body.is_empty() && !body.starts_with('#') {
                        break;
                    }
                    i += line.len() + 1;
                }
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Cow::Owned(out)
}
