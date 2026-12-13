use super::{fingerprint, BaselineSite};

pub(super) fn normalized_target<'a>(
    rule: &str,
    target: Option<&'a str>,
    import: Option<&str>,
) -> std::borrow::Cow<'a, str> {
    let Some(target) = target else {
        return std::borrow::Cow::Borrowed("");
    };
    if rule == "postgres-no-offset" {
        if let Some(rest) = target.strip_prefix("offset#") {
            if !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()) {
                return std::borrow::Cow::Borrowed("offset");
            }
        }
    }
    if rule == "query-reached-per-item" {
        if let Some(identity) = callback_target_identity(target, import) {
            return std::borrow::Cow::Owned(identity);
        }
    }
    std::borrow::Cow::Borrowed(target)
}

// Preserve the original caller-to-sink identity. Forwarding helpers and
// invocation coordinates explain that edge but can move independently.
fn callback_target_identity(target: &str, import: Option<&str>) -> Option<String> {
    let callee = import?;
    let (kind, path) = target.split_once(": ")?;
    let (before, sink) = path.split_once(") → ")?;
    let (route, location) = before.rsplit_once(" (")?;
    location.rsplit_once(':')?.1.parse::<u32>().ok()?;
    let (first, _) = route.split_once(" → ")?;
    let caller = if first == callee {
        String::new()
    } else {
        format!("{first} → ")
    };
    Some(format!("{kind}: {caller}{callee} → {sink}"))
}

pub(super) struct SiteInput<'a> {
    pub(super) rule: &'a str,
    pub(super) file: String,
    pub(super) line: Option<usize>,
    pub(super) source: &'a str,
    pub(super) message: &'a str,
    pub(super) target: Option<&'a str>,
    pub(super) import: Option<&'a str>,
    pub(super) exemption: Option<String>,
    pub(super) sql: Option<(String, Vec<String>)>,
}

pub(super) fn site(input: SiteInput<'_>) -> BaselineSite {
    let source = if input.rule == crate::codebase::rules::no_empty_or_comments_only_files::RULE_ID {
        ""
    } else {
        input.source
    };
    let scope = if input.line.is_some() { "line" } else { "file" };
    let text = source.split_whitespace().collect::<Vec<_>>().join(" ");
    let target = input.target.or_else(|| {
        (input.rule == "postgres-table-shape")
            .then(|| table_shape_object_identity(&input.file, input.message))
            .flatten()
    });
    let target = normalized_target(input.rule, target, input.import);
    let import = input.import.unwrap_or("");
    let (fp, legacy_fingerprints) = match input.sql {
        Some((fp, legacy)) => (fp, legacy),
        None => (
            fingerprint([scope, text.as_str(), target.as_ref(), import]),
            vec![super::legacy::non_sql_fingerprint(
                input.rule,
                &input.file,
                input.line,
                &text,
                input.message,
            )],
        ),
    };
    BaselineSite {
        diagnostic_file: None,
        kind: format!("advisory:{}", input.rule),
        analysis_profiles: Default::default(),
        file: input.file,
        line: input.line,
        fingerprint: fp,
        legacy_fingerprints,
        exemption: input.exemption,
        message: Some(input.message.to_owned()),
    }
}

fn table_shape_object_identity<'a>(file: &str, message: &'a str) -> Option<&'a str> {
    let rest = message.strip_prefix(file)?.strip_prefix(": ")?;
    let (object, _) = rest.split_once(": ")?;
    let (kind, name) = object.split_once(':')?;
    (!kind.is_empty()
        && kind
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || matches!(byte, b'_' | b'-'))
        && !name.is_empty())
    .then_some(object)
}
