use super::fingerprint;
use std::borrow::Cow;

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

pub(in crate::check_ratchet) fn without_helper_lines(detail: &str) -> Cow<'_, str> {
    const PREFIX: &str = "; helper lines [";
    let Some(start) = detail.find(PREFIX) else {
        return Cow::Borrowed(detail);
    };
    let rest = &detail[start + PREFIX.len()..];
    let Some(end) = rest.find(']') else {
        return Cow::Borrowed(detail);
    };
    if !rest[..end]
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b',' | b' '))
    {
        return Cow::Borrowed(detail);
    }
    Cow::Owned(format!("{}{}", &detail[..start], &rest[end + 1..]))
}

fn callback_identity(message: &str) -> Option<String> {
    if message.starts_with("per-item callback argument to `") {
        let (base, trace) = message.split_once(" has an unresolved target via ")?;
        let occurrence = trace
            .rfind(" (occurrence ")
            .map_or("", |start| &trace[start..]);
        return Some(format!("{base} has an unresolved target{occurrence}"));
    }
    let (summary, path) = message.rsplit_once("` via ")?;
    let (_, argument) = summary.rsplit_once("per-item callback argument `")?;
    let (callee, _) = argument.split_once("` reaches `")?;
    let (before, sink) = path.split_once(") → ")?;
    let (route, location) = before.rsplit_once(" (")?;
    location.rsplit_once(':')?.1.parse::<u32>().ok()?;
    let (first, _) = route.split_once(" → ")?;
    let source_function = if first == callee {
        String::new()
    } else {
        format!("{first} → ")
    };
    Some(format!("{summary}` via {source_function}{callee} → {sink}"))
}

pub(super) fn non_sql_fingerprint(
    rule: &str,
    file: &str,
    line: Option<usize>,
    text: &str,
    message: &str,
) -> String {
    let detail = without_helper_lines(detail(file, line, message));
    let callback = (rule == "query-reached-per-item")
        .then(|| callback_identity(&detail))
        .flatten();
    fingerprint([text, callback.as_deref().unwrap_or(&detail)])
}

pub(super) fn statement_fingerprint(
    statement: &str,
    file: &str,
    line: Option<usize>,
    message: &str,
) -> String {
    let detail = without_helper_lines(detail(file, line, message));
    fingerprint([statement, detail.as_ref()])
}
