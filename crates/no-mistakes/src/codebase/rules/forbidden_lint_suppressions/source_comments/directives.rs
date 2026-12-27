use super::Suppression;
use regex::Regex;
use std::sync::LazyLock;

// Only Ruff and tree-sitter comment tokens reach these anchored patterns.
static NOQA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^#\s*(ruff:\s*)?(?i:noqa)(?:\s*:(.*)|\s*(?:#.*)?|\s+[^:\s].*)$").unwrap()
});
static NOQA_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z]+[0-9]+").unwrap());
static TYPE_IGNORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^#\s*type:\s*ignore(?:\[\s*([a-zA-Z0-9_-]+(?:\s*,\s*[a-zA-Z0-9_-]+)*)\s*\])?\s*(?:#.*)?$",
    )
    .unwrap()
});
static NOLINT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^//nolint(?::([\w-]+(?:,[\w-]+)*))?\s*(?://.*)?$").unwrap());
static IGNORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^//lint:ignore\s+([\w-]+(?:,[\w-]+)*)\s+\S").unwrap());

pub(super) fn python(text: &str, line: usize, own_line: bool) -> Option<Suppression> {
    if let Some(captures) = NOQA.captures(text) {
        let directive = if captures.get(1).is_some() {
            if !own_line {
                return None;
            }
            "ruff: noqa"
        } else {
            "noqa"
        };
        let codes = match captures.get(2) {
            Some(list) => Some(noqa_codes(list.as_str())?),
            None => None,
        };
        return Some(item(directive, codes, line));
    }
    let captures = TYPE_IGNORE.captures(text)?;
    Some(item(
        "type: ignore",
        captures.get(1).map(|m| m.as_str()),
        line,
    ))
}

pub(super) fn go(text: &str, line: usize) -> Option<Suppression> {
    if let Some(captures) = NOLINT.captures(text) {
        return Some(item("nolint", captures.get(1).map(|m| m.as_str()), line));
    }
    let captures = IGNORE.captures(text)?;
    Some(item(
        "lint:ignore",
        captures.get(1).map(|m| m.as_str()),
        line,
    ))
}

fn separator(c: char) -> bool {
    c == ',' || c.is_whitespace()
}

// A reason ends the code list. A code joined to a nonseparator (F401-extra)
// invalidates it. Neither an invalid nor an empty list bans every rule.
fn noqa_codes(list: &str) -> Option<&str> {
    let text = list.split('#').next()?;
    let mut rest = text.trim_start_matches(separator);
    let mut end = None;
    while let Some(code) = NOQA_CODE.find(rest) {
        rest = &rest[code.end()..];
        if !rest.is_empty() && !rest.starts_with(separator) {
            return None;
        }
        end = Some(text.len() - rest.len());
        rest = rest.trim_start_matches(separator);
    }
    end.map(|i| &text[..i])
}

fn item(directive: &str, ids: Option<&str>, line: usize) -> Suppression {
    let mut rules: Vec<String> = ids
        .into_iter()
        .flat_map(|ids| ids.split(separator))
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    rules.sort();
    rules.dedup();
    Suppression {
        directive: directive.to_string(),
        rules,
        oxlint_rules: Vec::new(),
        line,
    }
}
