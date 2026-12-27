use super::Suppression;
use regex::Regex;
use std::sync::LazyLock;

// Only the parser's comment tokens reach these anchored patterns. Requiring
// the full directive prevents a malformed list from becoming a blanket ban.
static NOQA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^#\s*(ruff:\s*)?noqa(?:\s*:\s*([a-z]+[0-9]+(?:\s*,\s*[a-z]+[0-9]+)*))?\s*(?:#.*)?$",
    )
    .unwrap()
});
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
        return Some(item(directive, captures.get(2), line));
    }
    let captures = TYPE_IGNORE.captures(text)?;
    Some(item("type: ignore", captures.get(1), line))
}

pub(super) fn go(text: &str, line: usize) -> Option<Suppression> {
    if let Some(captures) = NOLINT.captures(text) {
        return Some(item("nolint", captures.get(1), line));
    }
    let captures = IGNORE.captures(text)?;
    Some(item("lint:ignore", captures.get(1), line))
}

fn item(directive: &str, ids: Option<regex::Match<'_>>, line: usize) -> Suppression {
    let mut rules: Vec<String> = ids
        .into_iter()
        .flat_map(|ids| ids.as_str().split(','))
        .map(|id| id.trim().to_owned())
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
