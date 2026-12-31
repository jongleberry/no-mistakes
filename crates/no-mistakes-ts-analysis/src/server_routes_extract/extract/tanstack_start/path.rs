pub(super) const TANSTACK_SOURCES: &[&str] = &[
    "@tanstack/react-router",
    "@tanstack/solid-router",
    "@tanstack/vue-router",
    "@tanstack/react-start",
    "@tanstack/solid-start",
    "@tanstack/react-start/server",
    "@tanstack/solid-start/server",
];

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

pub(super) fn normalize_tanstack_path(raw: &str) -> String {
    let mut out = Vec::new();
    for segment in raw.split('/') {
        if segment.is_empty() || segment.starts_with('_') {
            continue;
        }
        let unescaped = unescape_brackets(segment);
        if unescaped == "$" {
            out.push("**".to_string());
        } else if let Some(param) = unescaped.strip_prefix('$') {
            out.push(format!(":{param}"));
        } else {
            out.push(unescaped);
        }
    }
    if out.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", out.join("/"))
    }
}

fn unescape_brackets(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    let mut chars = segment.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '[' {
            let mut inner = String::new();
            while let Some(&next) = chars.peek() {
                chars.next();
                if next == ']' {
                    break;
                }
                inner.push(next);
            }
            out.push_str(&inner);
        } else {
            out.push(ch);
        }
    }
    out
}
