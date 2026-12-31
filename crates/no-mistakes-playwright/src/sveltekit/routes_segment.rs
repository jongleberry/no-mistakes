pub(super) fn is_group_segment(seg: &str) -> bool {
    seg.len() >= 2
        && seg.starts_with('(')
        && seg.ends_with(')')
        && !seg[1..seg.len() - 1].contains(')')
}

pub(super) fn translate_segment(seg: &str) -> String {
    if let Some((name, _)) = parse_bracket_param(seg, "[[", "]]", false) {
        return format!(":{name}?");
    }
    if let Some((name, _)) = parse_bracket_param(seg, "[...", "]", true) {
        if !name.contains(']') {
            return "**".to_string();
        }
    }
    if let Some((name, _)) = parse_bracket_param(seg, "[", "]", false) {
        if !name.starts_with('[')
            && !name.starts_with("...")
            && !name.starts_with("x+")
            && !name.starts_with("u+")
            && !name.contains(']')
        {
            return format!(":{name}");
        }
    }
    let mut out = String::new();
    let mut rest = seg;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some((content, consumed)) = take_bracket_token(after) else {
            out.push('[');
            rest = after;
            continue;
        };
        rest = &after[consumed..];
        if let Some(code) = content
            .strip_prefix("x+")
            .or_else(|| content.strip_prefix("u+"))
        {
            if let Some(decoded) = decode_escape(code) {
                out.push_str(&encode_pathname_chars(&decoded));
            } else {
                out.push('[');
                out.push_str(content);
                out.push(']');
            }
        } else if let Some((optional, is_rest, name)) = parse_inner_param(content) {
            if optional {
                out.push_str("[[");
                out.push_str(name);
                out.push_str("]]");
            } else if is_rest {
                out.push_str("[...");
                out.push_str(name);
                out.push(']');
            } else {
                out.push('[');
                out.push_str(name);
                out.push(']');
            }
        } else {
            out.push('[');
            out.push_str(content);
            out.push(']');
        }
    }
    out.push_str(rest);
    out
}

pub(super) fn collect_segment_matchers(seg: &str, out: &mut Vec<String>) {
    if let Some((_, Some(matcher))) = parse_bracket_param(seg, "[[", "]]", false) {
        out.push(matcher.to_string());
        return;
    }
    if let Some((_, Some(matcher))) = parse_bracket_param(seg, "[...", "]", true) {
        out.push(matcher.to_string());
        return;
    }
    let mut rest = seg;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some((content, consumed)) = take_bracket_token(after) else {
            break;
        };
        rest = &after[consumed..];
        if content.starts_with("x+") || content.starts_with("u+") {
            continue;
        }
        let inner = content.strip_prefix('[').unwrap_or(content);
        let inner = inner.strip_prefix("...").unwrap_or(inner);
        let inner = inner.strip_suffix(']').unwrap_or(inner);
        if let Some((name, matcher)) = inner.split_once('=') {
            if is_ident(name) && is_ident(matcher) {
                out.push(matcher.to_string());
            }
        }
    }
}

fn take_bracket_token(after_open: &str) -> Option<(&str, usize)> {
    let bytes = after_open.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b']' {
            if i + 1 < bytes.len() && bytes[i + 1] == b']' {
                return Some((&after_open[..i + 1], i + 2));
            }
            return Some((&after_open[..i], i + 1));
        }
        i += 1;
    }
    None
}

fn parse_bracket_param<'a>(
    seg: &'a str,
    prefix: &str,
    suffix: &str,
    _is_rest: bool,
) -> Option<(&'a str, Option<&'a str>)> {
    let inner = seg.strip_prefix(prefix)?.strip_suffix(suffix)?;
    let (name, matcher) = match inner.split_once('=') {
        Some((n, m)) => (n, Some(m)),
        None => (inner, None),
    };
    if !is_ident(name) || matcher.is_some_and(|m| !is_ident(m)) {
        return None;
    }
    Some((name, matcher))
}

fn parse_inner_param(content: &str) -> Option<(bool, bool, &str)> {
    let (optional, rest) = match content.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        Some(inner) => (true, inner),
        None => (false, content),
    };
    let (is_rest, rest) = match rest.strip_prefix("...") {
        Some(inner) => (true, inner),
        None => (false, rest),
    };
    let (name, matcher) = match rest.split_once('=') {
        Some((n, m)) => (n, Some(m)),
        None => (rest, None),
    };
    if !is_ident(name) || matcher.is_some_and(|m| !is_ident(m)) {
        return None;
    }
    Some((optional, is_rest, name))
}

fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn decode_escape(code: &str) -> Option<String> {
    let mut out = String::new();
    for part in code.split('-') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let cp = u32::from_str_radix(part, 16).ok()?;
        out.push(char::from_u32(cp)?);
    }
    Some(out)
}

fn encode_pathname_chars(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '/' => out.push_str("%2F"),
            '?' => out.push_str("%3F"),
            '#' => out.push_str("%23"),
            other => out.push(other),
        }
    }
    out
}
