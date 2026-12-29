use super::{fingerprint, whole_file, BaselineSite, CheckFactMap, SqlFingerprints};
use std::path::Path;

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
    let source_function = if first == callee {
        String::new()
    } else {
        format!("{first} → ")
    };
    Some(format!("{kind}: {source_function}{callee} → {sink}"))
}

pub(super) struct SiteInput<'a> {
    pub(super) rule: &'a str,
    pub(super) file: String,
    pub(super) line: Option<usize>,
    pub(super) source: &'a str,
    pub(super) message: &'a str,
    pub(super) legacy_message: Option<&'a str>,
    pub(super) target: Option<&'a str>,
    pub(super) import: Option<&'a str>,
    pub(super) exemption: Option<String>,
    pub(super) sql: Option<(String, Vec<String>)>,
}

pub(super) fn site_with_sql(
    root: &Path,
    facts: &CheckFactMap,
    sql: &mut SqlFingerprints,
    raw_file: &str,
    input: SiteInput<'_>,
    span: Option<(u32, u32)>,
) -> BaselineSite {
    let key = (input.rule, raw_file, input.line.unwrap_or(0), input.message);
    let (legacy_message, sql_digest) = if input.line.is_some() {
        sql.take_with_legacy(root, facts, key, (input.target, input.import), span)
    } else {
        (None, None)
    };
    site(SiteInput {
        legacy_message: legacy_message.as_deref(),
        sql: sql_digest,
        ..input
    })
}

pub(super) fn site(mut input: SiteInput<'_>) -> BaselineSite {
    let source = if input.rule == crate::codebase::rules::no_empty_or_comments_only_files::RULE_ID {
        ""
    } else {
        input.source
    };
    let whole_file = whole_file::applies(input.rule, input.line, input.target);
    let scope = if input.line.is_some() { "line" } else { "file" };
    let text = source.split_whitespace().collect::<Vec<_>>().join(" ");
    // Preserve the historical fingerprint slot for catalog objects, including
    // application-wide gaps whose view does not constrain file selection.
    let (target, import) = if input.rule == "postgres-table-shape" && input.target.is_none() {
        (input.import, None)
    } else {
        (input.target, input.import)
    };
    let target = normalized_target(input.rule, target, import);
    let import = import.unwrap_or("");
    let mut complexity_symbol = None;
    let (fp, legacy_fingerprints) = match input.sql.take() {
        Some((fp, mut legacy)) => {
            push_legacy_message(&mut legacy, &input, &text);
            (fp, legacy)
        }
        None => {
            let mut legacy = Vec::new();
            let mut identity = text.as_str();
            // Named complexity findings already carry the qualified symbol used by
            // the rule's own baseline. Keep line text for anonymous ordinals and
            // diagnostics shared by multiple sites, such as stale baseline rows.
            let named_function = input.rule == "complexity"
                && !matches!(
                    target.as_ref(),
                    "" | "stale-baseline" | "unanalyzable" | "<file>"
                )
                && !target.contains('#')
                && !matches!(
                    target.rsplit("::").next(),
                    Some("<closure>" | "<lambda>" | "<anonymous>")
                );
            if named_function {
                complexity_symbol = Some(target.to_string());
            }
            if whole_file || named_function {
                legacy.push(fingerprint([scope, text.as_str(), target.as_ref(), import]));
                identity = "";
            }
            if whole_file::newly_named(input.rule, input.line, input.target) {
                legacy.push(fingerprint([scope, text.as_str(), "", import]));
            }
            legacy.push(super::legacy::non_sql_fingerprint(
                input.rule,
                &input.file,
                input.line,
                &text,
                input.message,
            ));
            push_legacy_message(&mut legacy, &input, &text);
            let current = fingerprint([scope, identity, target.as_ref(), import]);
            (current, legacy)
        }
    };
    BaselineSite {
        complexity_symbol,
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

fn push_legacy_message(legacy: &mut Vec<String>, input: &SiteInput<'_>, text: &str) {
    if let Some(old) = input.legacy_message {
        let fp = super::legacy::non_sql_fingerprint(input.rule, &input.file, input.line, text, old);
        if !legacy.contains(&fp) {
            legacy.push(fp);
        }
    }
}
