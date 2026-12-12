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

// Preserve the original caller-to-sink identity. Forwarding helpers and
// invocation coordinates explain that edge but can move independently.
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
    let caller = if first == callee {
        String::new()
    } else {
        format!("{first} → ")
    };
    Some(format!("{summary}` via {caller}{callee} → {sink}"))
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
    let callback = (rule == "query-reached-per-item")
        .then(|| callback_identity(&detail))
        .flatten();
    let detail = callback.as_deref().unwrap_or(&detail);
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
        fingerprint: sql.unwrap_or_else(|| fingerprint([text.as_str(), detail])),
        exemption,
        message: Some(message.to_owned()),
    }
}
