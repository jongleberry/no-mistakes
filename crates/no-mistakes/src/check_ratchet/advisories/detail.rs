use super::{fingerprint, BaselineSite};

pub(in crate::check_ratchet) fn detail<'a>(
    file: &str,
    line: Option<usize>,
    message: &'a str,
) -> &'a str {
    let location = match line {
        Some(line) => format!("{file}:{line}: "),
        None => format!("{file}: "),
    };
    message.strip_prefix(&location).unwrap_or(message)
}
pub(in crate::check_ratchet) fn without_helper_lines(detail: &str) -> std::borrow::Cow<'_, str> {
    const PREFIX: &str = "; helper lines [";
    let Some(start) = detail.find(PREFIX) else {
        return std::borrow::Cow::Borrowed(detail);
    };
    let rest = &detail[start + PREFIX.len()..];
    let Some(end) = rest.find(']') else {
        return std::borrow::Cow::Borrowed(detail);
    };
    if !rest[..end]
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b',' | b' '))
    {
        return std::borrow::Cow::Borrowed(detail);
    }
    std::borrow::Cow::Owned(format!("{}{}", &detail[..start], &rest[end + 1..]))
}

pub(super) fn site(
    rule: &str,
    file: String,
    line: Option<usize>,
    source: &str,
    message: &str,
    exemption: Option<String>,
    sql: Option<String>,
) -> BaselineSite {
    let detail = without_helper_lines(detail(&file, line, message));
    let source = if rule == crate::codebase::rules::no_empty_or_comments_only_files::RULE_ID {
        ""
    } else {
        source
    };
    let text = source.split_whitespace().collect::<Vec<_>>().join(" ");
    BaselineSite {
        diagnostic_file: None,
        kind: format!("advisory:{rule}"),
        analysis_profiles: Default::default(),
        file,
        line,
        fingerprint: sql.unwrap_or_else(|| fingerprint([text.as_str(), detail.as_ref()])),
        exemption,
        message: Some(message.to_owned()),
    }
}
