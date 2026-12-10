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
