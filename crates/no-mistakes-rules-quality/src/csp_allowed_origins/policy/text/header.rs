use regex::{Captures, Regex};
use std::ops::Range;
use std::sync::LazyLock;

/// The header name, or a key that some servers use for it, such as
/// `contentSecurityPolicyReportOnly` or `content_security_policy`.
static NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)content[-_]?security[-_]?policy([-_]?report[-_]?only)?")
        .expect("the header name pattern is valid")
});

/// `<name>: value` or `<name>=value`, with a prefix such as Traefik's
/// `traefik.http.middlewares.site.headers.`.
static ASSIGNED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)^[^\s"'`$:=/]*content[-_]?security[-_]?policy([-_]?report[-_]?only)?\s*[:=]"#)
        .expect("the header value pattern is valid")
});

/// The value of a header, when it is on a line of its own.
static VALUE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)^[-\s"']*(?:value|content)["']?\s*[:=].*[\w$]"#)
        .expect("the value key pattern is valid")
});

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum HeaderName {
    Enforced,
    ReportOnly,
}

impl HeaderName {
    fn of(found: &Captures<'_>) -> Self {
        if found.get(1).is_some() {
            Self::ReportOnly
        } else {
            Self::Enforced
        }
    }

    /// The CSP header that `text` names last.
    pub(in super::super) fn last_in(text: &str) -> Option<Self> {
        Self::all_in(text).last().map(|(name, _)| name)
    }

    /// The header that a key of an object names.
    pub(in super::super) fn of_key(key: &str) -> Option<Self> {
        let found = NAME.captures_iter(key).last()?;
        (!key.trim().contains(char::is_whitespace)).then(|| Self::of(&found))
    }

    /// The header that a string names when it holds nothing else.
    pub(in super::super) fn of_word(text: &str) -> Option<Self> {
        let word = text.trim().trim_end_matches(':');
        let (name, at) = Self::all_in(word).last()?;
        (at.end == word.len() && !word.contains(char::is_whitespace)).then_some(name)
    }

    /// The header and the value of `<name>: value`, unless the value names a
    /// header too.
    pub(in super::super) fn split(text: &str) -> Option<(Self, &str)> {
        let text = text.trim();
        let found = ASSIGNED.captures(text)?;
        let value = text[found.get(0)?.end()..].trim();
        Self::last_in(value)
            .is_none()
            .then(|| (Self::of(&found), value))
    }

    /// The CSP headers that `text` names, and where. A variable such as
    /// `$content_security_policy` and the path of a `report-uri` name none.
    fn all_in(text: &str) -> impl Iterator<Item = (Self, Range<usize>)> + '_ {
        NAME.captures_iter(text).filter_map(|found| {
            let at = found.get(0)?.range();
            let before = &text[..at.start];
            let is_key = text[at.end..].trim_start().starts_with([':', '=']);
            let is_reference = before.ends_with(['$', '/'])
                || before.ends_with("${")
                || (before.ends_with('.') && !is_key);
            (!is_reference).then(|| (Self::of(&found), at))
        })
    }
}

/// The text after the last header name, or all of it without one.
fn after_name(text: &str) -> &str {
    HeaderName::all_in(text)
        .last()
        .map_or(text, |(_, at)| &text[at.end..])
}

/// Whether a statement ends between a header name and what follows `text`.
pub(super) fn ends_statement(text: &str) -> bool {
    after_name(text).contains(';')
}

/// Whether nothing below `line` can be the value of a header named so far: the
/// value is on the line, as a variable or as text without a directive, or the
/// line closes the object, the tag or the statement.
pub(super) fn ends_header(line: &str) -> bool {
    if line.starts_with(['}', ']', '$']) || line.starts_with("\"$") || VALUE_KEY.is_match(line) {
        return true;
    }
    if HeaderName::last_in(line).is_none() {
        return false;
    }
    // `"key": "<name>",` and `<name>: >` leave the value to the next line.
    let rest = after_name(line);
    rest.contains(|ch: char| ch.is_alphanumeric() || matches!(ch, '$' | ';' | '_'))
        || (rest.contains('>') && !rest.contains(':'))
}

/// Splits `Header: value`. A colon in a source, such as `https://`, does not
/// end a header name.
pub(super) fn split_prefix(line: &str) -> Option<(&str, &str)> {
    let (prefix, rest) = line.split_once(':')?;
    if prefix.is_empty()
        || prefix.chars().any(char::is_whitespace)
        || matches!(
            prefix.to_ascii_lowercase().as_str(),
            "http" | "https" | "ws" | "wss"
        )
        || rest.starts_with("//")
    {
        return None;
    }
    Some((prefix, rest.trim()))
}
