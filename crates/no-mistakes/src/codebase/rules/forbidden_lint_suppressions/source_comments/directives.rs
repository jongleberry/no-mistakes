use super::Suppression;
use regex::Regex;
use std::sync::LazyLock;

// Only Ruff and tree-sitter comment tokens reach these anchored patterns.
static NOQA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^#\s*(ruff|flake8)\s*:\s*|#\s*)(?i:noqa)(?:\s*:(.*)|\s*(?:#.*)?|\s+[^:\s].*)$")
        .unwrap()
});
static NOQA_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z]+[0-9]+").unwrap());
static TYPE_IGNORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^#\s*type:\s*ignore(?:\s*\[\s*([a-zA-Z0-9_-]*(?:\s*,\s*[a-zA-Z0-9_-]*)*)\s*\])?\s*(?:#.*)?$",
    )
    .unwrap()
});
static IGNORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^//(lint:(?:file-)?ignore)\s+(\S+)\s+\S").unwrap());

// Ruff accepts a later # noqa after an inline note. Mypy also accepts
// a trailing marker after an actual type comment, but not ordinary prose.
pub(super) fn python(text: &str, line: usize, own_line: bool) -> impl Iterator<Item = Suppression> {
    let ignore = TYPE_IGNORE
        .captures(text)
        .or_else(|| trailing_ignore(text, own_line))
        .map(|captures| item("type: ignore", captures.get(1).map(|m| m.as_str()), line));
    ignore.into_iter().chain(noqa(text, line, own_line))
}

fn trailing_ignore(text: &str, own_line: bool) -> Option<regex::Captures<'_>> {
    if own_line {
        return None;
    }
    let annotation = text.strip_prefix('#')?.trim_start().strip_prefix("type:")?;
    let (hint, suffix) = annotation.split_at(annotation.find('#')?);
    let captures = TYPE_IGNORE.captures(suffix)?;
    ruff_python_parser::parse_expression(hint.trim()).ok()?;
    Some(captures)
}

fn noqa(text: &str, line: usize, own_line: bool) -> Option<Suppression> {
    let captures = NOQA.captures(text)?;
    if own_line && captures.get(0)?.start() != 0 {
        return None;
    }
    let directive = if let Some(marker) = captures.get(1) {
        if !own_line {
            return None;
        }
        if marker.as_str() == "flake8" {
            "flake8: noqa"
        } else {
            "ruff: noqa"
        }
    } else {
        "noqa"
    };
    let codes = match captures.get(2) {
        Some(list) => noqa_codes(list.as_str())?,
        None => Vec::new(),
    };
    Some(with_rules(directive, codes, line))
}

pub(super) fn go(text: &str, line: usize) -> Option<Suppression> {
    if let Some(rest) = text.trim_start_matches(['/', ' ']).strip_prefix("nolint") {
        return nolint(rest, line);
    }
    let captures = IGNORE.captures(text)?;
    let suppression = item(
        captures.get(1)?.as_str(),
        Some(captures.get(2)?.as_str()),
        line,
    );
    (!suppression.rules.is_empty()).then_some(suppression)
}

// golangci-lint tolerates spaces after the slashes and normalizes each
// comma-separated name independently. An empty named list is not a blanket.
fn nolint(rest: &str, line: usize) -> Option<Suppression> {
    if rest.is_empty() || rest.starts_with(' ') {
        return Some(item("nolint", None, line));
    }
    let names = rest.strip_prefix(':')?.split("//").next()?;
    let rules: Vec<_> = names
        .split(',')
        .map(str::trim)
        .filter(|id| {
            !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        })
        .map(str::to_ascii_lowercase)
        .collect();
    (!rules.is_empty()).then(|| with_rules("nolint", rules, line))
}

fn separator(c: char) -> bool {
    c == ',' || c.is_whitespace()
}

// Ruff recovers joined codes (F401E501), but a malformed suffix such as
// F401-extra invalidates the directive. A separate reason ends the list.
fn noqa_codes(list: &str) -> Option<Vec<String>> {
    let mut rest = list.split('#').next()?.trim_start_matches(separator);
    let mut codes = Vec::new();
    while let Some(code) = NOQA_CODE.find(rest) {
        codes.push(code.as_str().to_owned());
        rest = &rest[code.end()..];
        if !rest.is_empty() && !rest.starts_with(separator) && !NOQA_CODE.is_match(rest) {
            return None;
        }
        rest = rest.trim_start_matches(separator);
    }
    (!codes.is_empty()).then_some(codes)
}

fn item(directive: &str, ids: Option<&str>, line: usize) -> Suppression {
    let rules = ids
        .into_iter()
        .flat_map(|ids| ids.split(separator))
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    with_rules(directive, rules, line)
}

fn with_rules(directive: &str, mut rules: Vec<String>, line: usize) -> Suppression {
    rules.sort();
    rules.dedup();
    Suppression {
        directive: directive.to_string(),
        rules,
        oxlint_rules: Vec::new(),
        line,
    }
}
