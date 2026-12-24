#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum HeaderName {
    Enforced,
    ReportOnly,
}

impl HeaderName {
    /// The CSP header that `text` names last.
    pub(in super::super) fn last_in(text: &str) -> Option<Self> {
        Self::split_last(text).map(|(name, _)| name)
    }

    /// The CSP header that `text` names last, and the text after the name.
    fn split_last(text: &str) -> Option<(Self, &str)> {
        const ENFORCED: &str = "content-security-policy";
        const REPORT_ONLY: &str = "-report-only";
        let lower = text.to_ascii_lowercase();
        let end = lower.rfind(ENFORCED)? + ENFORCED.len();
        Some(if lower[end..].starts_with(REPORT_ONLY) {
            (Self::ReportOnly, &text[end + REPORT_ONLY.len()..])
        } else {
            (Self::Enforced, &text[end..])
        })
    }
}

/// Whether `line` names a header and leaves no value for the next line: a word
/// such as `$policy` is the value, and `;` ends the statement. Only
/// punctuation, as in `"key": "<name>",` or `<name>: >`, leaves it open.
pub(super) fn ends_after_name(line: &str) -> bool {
    HeaderName::split_last(line).is_some_and(|(_, rest)| {
        rest.contains(|ch: char| ch.is_alphanumeric() || matches!(ch, '$' | ';'))
    })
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
