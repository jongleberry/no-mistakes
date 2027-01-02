pub(super) const TANSTACK_SOURCES: &[&str] = &[
    "@tanstack/react-router",
    "@tanstack/solid-router",
    "@tanstack/vue-router",
    "@tanstack/react-start",
    "@tanstack/solid-start",
    "@tanstack/react-start/server",
    "@tanstack/solid-start/server",
];

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct NormalizedTanstackPath {
    pub(super) reported: String,
    pub(super) matching: String,
}

pub(super) fn tanstack_method(key: &str) -> Option<&'static str> {
    match key.to_ascii_lowercase().as_str() {
        "get" => Some("get"),
        "post" => Some("post"),
        "put" => Some("put"),
        "patch" => Some("patch"),
        "delete" => Some("delete"),
        "head" => Some("head"),
        "options" => Some("options"),
        "any" | "all" => Some("all"),
        _ => None,
    }
}

pub(super) fn normalize_tanstack_path(raw: &str) -> NormalizedTanstackPath {
    let mut reported = Vec::new();
    let mut matching = Vec::new();
    for segment in raw.split('/') {
        if segment.is_empty() {
            continue;
        }
        let mut chars = parse_escaped_chars(segment);
        if chars.is_empty() || is_route_group(&chars) || chars[0] == ('_', false) {
            continue;
        }
        if chars.last() == Some(&('_', false)) {
            chars.pop();
            if chars.is_empty() {
                continue;
            }
        }
        let (rep, mat) = normalize_segment(&chars);
        reported.push(rep);
        matching.push(mat);
    }
    NormalizedTanstackPath {
        reported: join_segments(&reported),
        matching: join_segments(&matching),
    }
}

fn parse_escaped_chars(segment: &str) -> Vec<(char, bool)> {
    let mut out = Vec::with_capacity(segment.len());
    let mut chars = segment.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '[' {
            let mut inner = Vec::new();
            let mut closed = false;
            for next in chars.by_ref() {
                if next == ']' {
                    closed = true;
                    break;
                }
                inner.push(next);
            }
            if closed {
                out.extend(inner.into_iter().map(|c| (c, true)));
            } else {
                out.push(('[', false));
                out.extend(inner.into_iter().map(|c| (c, false)));
            }
        } else {
            out.push((ch, false));
        }
    }
    out
}

fn is_route_group(chars: &[(char, bool)]) -> bool {
    chars.len() > 2 && chars[0] == ('(', false) && chars[chars.len() - 1] == (')', false)
}

fn normalize_segment(chars: &[(char, bool)]) -> (String, String) {
    if chars[0] == ('$', false) {
        if chars.len() == 1 {
            return ("**".to_string(), "**".to_string());
        }
        let name = plain_text(&chars[1..]);
        let param = format!(":{name}");
        return (param.clone(), param);
    }
    if let Some((rep, mat)) = normalize_braced_segment(chars) {
        return (rep, mat);
    }
    let literal = plain_text(chars);
    (literal.clone(), literal)
}

fn normalize_braced_segment(chars: &[(char, bool)]) -> Option<(String, String)> {
    let open = chars.iter().position(|&c| c == ('{', false))?;
    let rel_close = chars[open + 1..].iter().position(|&c| c == ('}', false))?;
    let close = open + 1 + rel_close;
    let inner = &chars[open + 1..close];
    let prefix = plain_text(&chars[..open]);
    let suffix = plain_text(&chars[close + 1..]);
    let (optional, rest) = if inner.first() == Some(&('-', false)) {
        (true, &inner[1..])
    } else {
        (false, inner)
    };
    if rest.first() != Some(&('$', false)) {
        return None;
    }
    let name = plain_text(&rest[1..]);
    let affixed = !prefix.is_empty() || !suffix.is_empty();
    if optional {
        if name.is_empty() {
            return None;
        }
        if affixed {
            let pat = format!("{prefix}<str:{name}>{suffix}");
            return Some((pat.clone(), pat));
        }
        return Some((format!(":{name}"), format!(":{name}?")));
    }
    if name.is_empty() {
        if affixed {
            let pat = format!("{prefix}<path:splat>{suffix}");
            return Some((pat.clone(), pat));
        }
        return Some(("**".to_string(), "**".to_string()));
    }
    if affixed {
        let pat = format!("{prefix}<str:{name}>{suffix}");
        return Some((pat.clone(), pat));
    }
    let param = format!(":{name}");
    Some((param.clone(), param))
}

fn plain_text(chars: &[(char, bool)]) -> String {
    chars.iter().map(|&(c, _)| c).collect()
}

fn join_segments(segments: &[String]) -> String {
    if segments.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", segments.join("/"))
    }
}
