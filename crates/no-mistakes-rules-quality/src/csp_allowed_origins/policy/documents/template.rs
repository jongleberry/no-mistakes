//! Template actions, such as `{{ .Values.origin }}` or `<%= origin %>`. An action
//! can hold quotes, commas and semicolons that mean nothing in the file around
//! it, so it goes before anything else is read.
use regex::{Captures, Regex};
use std::borrow::Cow;
use std::sync::LazyLock;

/// What stands for a value that is only known when the template runs. It is no
/// CSP source and no directive.
pub(super) const UNKNOWN: &str = "_";

static ACTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)\{\{-?(.*?)\}\}|\{%.*?%\}|<%(.*?)%>").expect("the action pattern is valid")
});

/// Actions that decide what is written and write nothing themselves.
static CONTROL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:if|else|end|range|with|define|block|break|continue)\b|^[#/^!]|^\$\w+\s*:?=")
        .expect("the control pattern is valid")
});

/// `text` with each action replaced by the value it writes, which is unknown, or
/// by nothing. Both branches of a condition stay.
pub(in super::super) fn fill(text: &str) -> Cow<'_, str> {
    ACTION.replace_all(text, |action: &Captures<'_>| {
        let writes = match (action.get(1), action.get(2)) {
            (Some(inner), _) => !CONTROL.is_match(inner.as_str().trim()),
            (_, Some(inner)) => inner.as_str().starts_with(['=', '-']),
            _ => false,
        };
        if writes {
            UNKNOWN
        } else {
            ""
        }
    })
}
