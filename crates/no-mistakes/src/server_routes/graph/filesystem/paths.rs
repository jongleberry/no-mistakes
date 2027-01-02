use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

pub(super) fn route(relative: &Path, base: &str, kit: bool) -> Option<String> {
    let mut result = base.trim_end_matches('/').to_owned();
    let mut parts = relative.iter().peekable();
    while let Some(part) = parts.next() {
        let mut part = part.to_str()?;
        if kit {
            if parts.peek().is_none() || (part.starts_with('(') && part.ends_with(')')) {
                continue;
            }
        } else {
            if part.starts_with('_') || (part.starts_with('.') && part != ".well-known") {
                return None;
            }
            if parts.peek().is_none() {
                part = part.rsplit_once('.')?.0;
                if part == "index" {
                    continue;
                }
            }
        }
        result.push('/');
        result.push_str(&segment(part, kit)?);
    }
    Some(if result.is_empty() {
        "/".into()
    } else {
        result
    })
}

fn segment(part: &str, kit: bool) -> Option<String> {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[?([^\[\]]+)\]\]?").unwrap());
    let mut result = String::new();
    let mut end = 0;
    for captures in TOKEN.captures_iter(part) {
        let token = captures.get(0)?;
        result.push_str(&part[end..token.start()]);
        end = token.end();
        let content = &captures[1];
        if kit && (content.starts_with("x+") || content.starts_with("u+")) {
            for hex in content[2..].split('-') {
                let c = char::from_u32(u32::from_str_radix(hex, 16).ok()?)?;
                if matches!(c, '%' | '/' | '?' | '#' | '*') {
                    result.push_str(&format!("%{:02X}", c as u32));
                } else {
                    result.push(c);
                }
            }
        } else if content.starts_with("...") {
            result.push_str("**");
        } else if kit && token.as_str().starts_with("[[") {
            let name = content.split('=').next()?;
            result.push_str(&format!(":{name}?"));
        } else {
            result.push('*');
        }
    }
    result.push_str(&part[end..]);
    Some(result)
}

// A terminal '*' in the shared matcher consumes multiple segments. Keep a
// single parameter bounded, even at the end of an endpoint.
pub(super) fn matching(raw: &str) -> String {
    raw.split('/')
        .map(|part| match part {
            "*" => ":param".into(),
            "**" => "**".into(),
            _ if part.contains('*') => {
                let (prefix, tail) = part.split_once('*').unwrap();
                let suffix = tail.rsplit('*').next().unwrap_or_default();
                let kind = if part.contains("**") { "path" } else { "str" };
                format!("{prefix}<{kind}:param>{suffix}")
            }
            _ => part.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("/")
}

// Show the two concrete shapes of a single optional segment. With several
// independent optionals retain the matcher's :name? syntax to avoid 2^n rows.
pub(super) fn variants(raw: String) -> Vec<String> {
    let mut optionals = raw
        .split('/')
        .enumerate()
        .filter(|(_, part)| part.starts_with(':') && part.ends_with('?'));
    let Some((index, _)) = optionals.next() else {
        return vec![raw];
    };
    if optionals.next().is_some() {
        return vec![raw];
    }
    let mut parts: Vec<_> = raw.split('/').collect();
    parts[index] = "*";
    let present = parts.join("/");
    parts.remove(index);
    let absent = parts.join("/");
    vec![
        present,
        if absent.is_empty() {
            "/".into()
        } else {
            absent
        },
    ]
}
