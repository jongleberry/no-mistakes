#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum HeaderName {
    Enforced,
    ReportOnly,
}

impl HeaderName {
    /// The CSP header that `text` names last.
    pub(in super::super) fn last_in(text: &str) -> Option<Self> {
        const ENFORCED: &str = "content-security-policy";
        let text = text.to_ascii_lowercase();
        let rest = &text[text.rfind(ENFORCED)? + ENFORCED.len()..];
        Some(if rest.starts_with("-report-only") {
            Self::ReportOnly
        } else {
            Self::Enforced
        })
    }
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
