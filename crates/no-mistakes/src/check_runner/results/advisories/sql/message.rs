mod legacy;
pub(crate) mod rule_text;
pub(super) use legacy::legacy_message;

use no_mistakes::codebase::postgres::{SqlObligationVerdict, SqlResidualReason, SqlVerdictStatus};
use no_mistakes_postgres_engine::verdict::FRAGMENT_REWRITE;
use std::borrow::Cow;
use std::collections::BTreeSet;

pub(super) fn format_advisory(
    verdict: &SqlObligationVerdict,
    rows: &[&SqlObligationVerdict],
    line: usize,
    multiple_applications: bool,
    complete_policy_advice: bool,
) -> String {
    let app_prefix = application_prefix(verdict, multiple_applications);
    let body = format_reasons(&verdict.rule, &verdict.file, rows);
    let prefix = format_known_prefix(rows, true);
    let helpers = format_helpers(rows);
    let mixed = !complete_policy_advice
        && rows
            .iter()
            .any(|row| row.status == SqlVerdictStatus::Violation);
    let lead = if mixed {
        "proved a violation, but remaining SQL is unresolved: "
    } else {
        ""
    };
    format!(
        "{}:{line}: {app_prefix}{lead}{body}{prefix}{helpers}",
        verdict.file
    )
}

pub(super) fn application_prefix(verdict: &SqlObligationVerdict, multiple: bool) -> String {
    let Some(app) = verdict.application.as_ref() else {
        return String::new();
    };
    crate::codebase::check_facts::QueryApplication::label(app.index, app.name.as_deref(), multiple)
}

fn format_reasons(rule: &str, file: &str, rows: &[&SqlObligationVerdict]) -> String {
    let is_js_ts = is_js_ts_file(file);
    let mut translated = BTreeSet::new();
    let mut prose = BTreeSet::new();
    let mut rewrite = None;
    let mut low_tier = BTreeSet::new();
    for raw in rows
        .iter()
        .flat_map(|row| row.residual_reasons.iter().map(String::as_str))
    {
        if let Some(reason) = SqlResidualReason::parse_code(raw) {
            translated.insert(adapt_language(translate_reason(rule, reason), is_js_ts));
        } else if is_low_guidance(raw) {
            low_tier.insert(raw);
        } else {
            let raw = raw.strip_suffix(FRAGMENT_REWRITE).map_or(raw, |reason| {
                rewrite = Some(Cow::Borrowed(FRAGMENT_REWRITE));
                reason.trim_end()
            });
            prose.insert(translate_prose(rule, raw, is_js_ts));
        }
    }
    let parts = translated
        .into_iter()
        .chain(prose)
        .chain(rewrite)
        .chain(low_tier.into_iter().map(Cow::Borrowed));
    let mut out = String::new();
    for part in parts {
        if !out.is_empty() {
            out.push_str(if out.ends_with('.') {
                " "
            } else if part.as_ref() == FRAGMENT_REWRITE {
                ". "
            } else {
                "; "
            });
        }
        out.push_str(&part);
    }
    out
}

fn translate_reason(rule: &str, reason: SqlResidualReason) -> &'static str {
    match reason {
        SqlResidualReason::OpaqueSqlTail | SqlResidualReason::UnresolvedSqlFragment => {
            rule_text::unrecoverable_sql(rule).unwrap_or_else(|| reason.explanation())
        }
        SqlResidualReason::InvalidSql => {
            rule_text::unparsed_sql(rule).unwrap_or_else(|| reason.explanation())
        }
        SqlResidualReason::UnknownRelation if rule == "postgres-bounded-statements" => {
            "the row count of a referenced table or view is unknown; add it to the schema catalog if it is missing, set viewBounds for a view, or set unanalyzable: ignore"
        }
        _ => reason.explanation(),
    }
}

fn is_js_ts_file(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("");
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs"
    )
}

fn adapt_language(text: &'static str, is_js_ts: bool) -> Cow<'static, str> {
    if !is_js_ts && text.contains(" or trusted tagged template") {
        Cow::Owned(text.replace(" or trusted tagged template", ""))
    } else {
        Cow::Borrowed(text)
    }
}

fn translate_prose<'a>(rule: &str, raw: &'a str, is_js_ts: bool) -> Cow<'a, str> {
    if raw == "SQL could not be analyzed"
        || raw == "SQL could not be analyzed for canonical conflict ordering"
    {
        return adapt_language(
            rule_text::unparsed_sql(rule).unwrap_or(SqlResidualReason::InvalidSql.explanation()),
            is_js_ts,
        );
    }
    for reason in [
        SqlResidualReason::UnclassifiedView,
        SqlResidualReason::UnverifiedViewColumns,
    ] {
        if let Some(view) = raw
            .strip_prefix(reason.code())
            .and_then(|rest| rest.strip_prefix(": "))
        {
            return Cow::Owned(format!("{} (`{view}`)", reason.explanation()));
        }
    }
    for prefix in ["unknown-relation-width: ", "unknown-row-wildcard: "] {
        if let Some(rest) = raw.strip_prefix(prefix) {
            return Cow::Borrowed(rest);
        }
    }
    Cow::Borrowed(raw)
}

fn is_low_guidance(raw: &str) -> bool {
    raw.starts_with("SQL is unanalyzable at effort low")
        || raw.starts_with("SQL identifier provenance is unanalyzable at effort low")
        || raw.starts_with("leading annotation is not visible at effort low")
}

pub(super) fn format_known_prefix(rows: &[&SqlObligationVerdict], replace_markers: bool) -> String {
    rows.iter()
        .filter_map(|row| row.known_prefix.as_deref())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|text| {
            let display = if replace_markers {
                replace_placeholders(text)
            } else {
                text.to_string()
            };
            format!(
                "; known SQL prefix {:?}",
                display.chars().take(160).collect::<String>()
            )
        })
        .collect()
}

pub(super) fn replace_placeholders(text: &str) -> String {
    const MARKER: &str = "sql_placeholder_";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(MARKER) {
        let after = &rest[at + MARKER.len()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        let generated = digits > 0 && after.as_bytes()[0] != b'0';
        out.push_str(&rest[..at]);
        if generated {
            out.push_str("${\u{2026}}");
            rest = &after[digits..];
        } else {
            out.push_str(MARKER);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

pub(super) fn format_helpers(rows: &[&SqlObligationVerdict]) -> String {
    let helper_lines = rows
        .iter()
        .flat_map(|row| row.helper_lines.iter().copied())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    if helper_lines.is_empty() {
        String::new()
    } else {
        format!("; helper lines {helper_lines:?}")
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
