//! What a string of any format holds, once the format says where it starts and
//! ends:
//!
//! 1. `<name>: <policy>` or `<name>=<policy>`: the rest is the header's value.
//! 2. Text that starts with a directive, or that a header name belongs to: all
//!    of it is the policy. Quotes in it, as in `'sha256-…='`, mean nothing.
//! 3. Other text with a header name, a double quote or several lines: server
//!    configuration, which [`super::text`] reads.
use super::text::{parse_policies_from_text, HeaderName};
use super::{CspPolicy, CspPolicySet};
use std::borrow::Cow;

/// Whether `text` holds a policy, also one that is not enforced.
pub(super) fn read(text: &str, header: Option<HeaderName>, policies: &mut CspPolicySet) -> bool {
    let (header, value) =
        HeaderName::split(text).map_or((header, text), |(name, value)| (Some(name), value));
    let value = unwrap(value);
    if is_configuration(value, header) {
        let nested = parse_policies_from_text(value);
        let has_policy = !nested.is_empty() || nested.left_out_report_only();
        policies.extend(nested);
        return has_policy;
    }
    let value = one_line(value);
    let found = match header {
        Some(_) => CspPolicy::parse_list(&value),
        None => CspPolicy::parse_unnamed(&value),
    };
    let has_policy = !found.is_empty();
    policies.add(found, header == Some(HeaderName::ReportOnly));
    has_policy
}

/// Whether [`read`] looks for policies inside `text`, instead of taking all of
/// it for one.
pub(super) fn is_configuration(text: &str, header: Option<HeaderName>) -> bool {
    let text = unwrap(text);
    if starts_with_directive(text) {
        return false;
    }
    // A comment can stand above the first directive.
    HeaderName::last_in(text).is_some()
        || (header.is_none()
            && text.contains(['"', '\n'])
            && !starts_with_directive(one_line(text).trim_start_matches([';', ' '])))
}

pub(super) fn starts_with_directive(text: &str) -> bool {
    let first = text.trim_start().split([';', ',']).next();
    first
        .and_then(|directive| directive.split_whitespace().next())
        .is_some_and(is_directive)
}

fn is_directive(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    let is_name = word.chars().all(|ch| ch.is_ascii_lowercase() || ch == '-');
    is_name
        && ["-src", "-src-elem", "-src-attr"]
            .iter()
            .any(|end| word.ends_with(end))
        || matches!(
            word.as_str(),
            "base-uri"
                | "block-all-mixed-content"
                | "form-action"
                | "frame-ancestors"
                | "report-to"
                | "report-uri"
                | "require-trusted-types-for"
                | "trusted-types"
                | "upgrade-insecure-requests"
        )
}

/// A second pair of quotes around a policy, as API Gateway needs it.
pub(super) fn unwrap(text: &str) -> &str {
    let text = text.trim();
    ['"', '\'']
        .into_iter()
        .filter_map(|quote| text.strip_prefix(quote)?.strip_suffix(quote))
        .find(|inner| starts_with_directive(inner))
        .unwrap_or(text)
}

/// A policy of several lines as one line. A line goes on with the directive
/// above it, unless it starts with a directive. Comments and other headers are
/// no part of it.
pub(super) fn one_line(text: &str) -> Cow<'_, str> {
    if !text.contains('\n') {
        return Cow::Borrowed(text);
    }
    let mut policy = String::new();
    for line in text.lines() {
        let line = line.trim().trim_end_matches('\\');
        if line.starts_with('#') || line.starts_with("//") || is_header(line) {
            continue;
        }
        policy.push_str(if starts_with_directive(line) {
            "; "
        } else {
            " "
        });
        policy.push_str(line);
    }
    Cow::Owned(policy)
}

/// `X-Frame-Options: DENY`, and not a source such as `https:`.
fn is_header(line: &str) -> bool {
    let name = line.split(char::is_whitespace).next().unwrap_or_default();
    name.strip_suffix(':').is_some_and(|name| {
        name.contains('-') && !name.ends_with("-extension")
            || name.starts_with(|first: char| first.is_ascii_uppercase())
    })
}
