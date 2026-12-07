/// Parsed `${{ ... }}` or bare `if:` reference to the `secrets` context.
pub struct SecretReference {
    pub name: Option<String>,
    pub line_offset: usize,
}

/// Collect static and dynamic `secrets` references inside `text`.
#[must_use]
pub fn collect(text: &str, bare: bool) -> Vec<SecretReference> {
    let mut found = Vec::new();
    if bare {
        scan(text, 0, &mut found);
        return found;
    }
    let mut rest = text;
    let mut consumed = 0;
    while let Some(start) = rest.find("${{") {
        let body = start + 3;
        let Some(end) = expression_end(&rest[body..]) else {
            found.push(SecretReference {
                name: None,
                line_offset: text[..consumed + start].matches('\n').count(),
            });
            break;
        };
        let base_offset = text[..consumed + body].matches('\n').count();
        scan(&rest[body..body + end], base_offset, &mut found);
        consumed += body + end + 2;
        rest = &text[consumed..];
    }
    found
}

fn expression_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if matches!(bytes[at], b'\'' | b'"') {
            at = quoted_end(bytes, at);
        } else if bytes.get(at..at + 2) == Some(b"}}") {
            return Some(at);
        } else {
            at += 1;
        }
    }
    None
}

fn scan(text: &str, base_offset: usize, found: &mut Vec<SecretReference>) {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if matches!(bytes[at], b'\'' | b'"') {
            at = quoted_end(bytes, at);
            continue;
        }
        if !bytes
            .get(at..at + 7)
            .is_some_and(|part| part.eq_ignore_ascii_case(b"secrets"))
            || has_disqualifying_prefix(bytes, at)
            || bytes.get(at + 7).is_some_and(|byte| identifier(*byte))
        {
            at += 1;
            continue;
        }
        let start = at;
        at += 7;
        let access = static_access(text, at);
        let name = access.as_ref().map(|(name, _)| name.clone());
        if let Some((_, end)) = access {
            at = end;
        }
        found.push(SecretReference {
            name,
            line_offset: base_offset + text[..start].matches('\n').count(),
        });
    }
}

fn static_access(text: &str, mut at: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    skip_space(bytes, &mut at);
    if bytes.get(at) == Some(&b'.') {
        at += 1;
        skip_space(bytes, &mut at);
        let start = at;
        while bytes.get(at).is_some_and(|byte| identifier(*byte)) {
            at += 1;
        }
        return (at > start).then(|| (text[start..at].to_owned(), at));
    }
    if bytes.get(at) != Some(&b'[') {
        return None;
    }
    at += 1;
    skip_space(bytes, &mut at);
    // GitHub expression strings are single-quoted. Double quotes throw, so
    // `secrets["FOO"]` is not the static name FOO.
    if bytes.get(at) != Some(&b'\'') {
        return None;
    }
    let end = quoted_end(bytes, at);
    let name = text.get(at + 1..end.checked_sub(1)?)?;
    if name.is_empty() {
        return None;
    }
    at = end;
    skip_space(bytes, &mut at);
    (bytes.get(at) == Some(&b']')).then(|| (name.to_owned(), at + 1))
}

fn skip_space(bytes: &[u8], at: &mut usize) {
    while bytes.get(*at).is_some_and(u8::is_ascii_whitespace) {
        *at += 1;
    }
}

fn has_disqualifying_prefix(bytes: &[u8], at: usize) -> bool {
    let Some(mut prev) = at.checked_sub(1) else {
        return false;
    };
    // Step/job ids such as `load-secrets` contain hyphens.
    if identifier(bytes[prev]) || matches!(bytes[prev], b'.' | b'-') {
        return true;
    }
    while bytes[prev].is_ascii_whitespace() {
        let Some(next) = prev.checked_sub(1) else {
            return false;
        };
        prev = next;
    }
    bytes[prev] == b'.'
}

fn identifier(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn quoted_end(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut at = start + 1;
    while at < bytes.len() {
        if bytes[at] == quote {
            if bytes.get(at + 1) == Some(&quote) {
                at += 2;
            } else {
                return at + 1;
            }
        } else {
            at += 1;
        }
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::collect;

    #[test]
    fn ignores_spaced_property_dereference_while_keeping_leading_space_secrets() {
        assert!(collect("${{ steps.foo.outputs . secrets.NAME }}", false).is_empty());
        let leading = collect("${{   secrets.NAME }}", false);
        assert_eq!(leading.len(), 1);
        assert_eq!(leading[0].name.as_deref(), Some("NAME"));
        let bare = collect("secrets.NAME != ''", true);
        assert_eq!(bare.len(), 1);
        assert_eq!(bare[0].name.as_deref(), Some("NAME"));
    }
}
