use no_mistakes::codebase::postgres::{SqlObligationVerdict, SqlVerdictStatus};
use std::collections::BTreeSet;

pub(in super::super) fn legacy_message(
    verdict: &SqlObligationVerdict,
    rows: &[&SqlObligationVerdict],
    line: usize,
    complete_policy_advice: bool,
) -> String {
    let reasons = rows
        .iter()
        .flat_map(|row| row.residual_reasons.iter().map(String::as_str))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ");
    let checks = rows
        .iter()
        .map(|row| row.subcheck.as_str())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ");
    let prefix = super::format_known_prefix(rows, false);
    let helpers = super::format_helpers(rows);
    let application = verdict
        .application
        .as_ref()
        .map_or_else(String::new, |app| {
            app.name.as_ref().map_or_else(
                || format!(" application #{}", app.index),
                |name| format!(" application {name:?} (#{})", app.index),
            )
        });
    let outcome = if complete_policy_advice {
        "reports an advisory violation for"
    } else if rows
        .iter()
        .any(|row| row.status == SqlVerdictStatus::Violation)
    {
        "proved a violation, but remaining SQL is unresolved for"
    } else {
        "has unresolved SQL for"
    };
    format!(
        "{}:{line}: {}{application} {outcome} {checks}: {reasons}{prefix}{helpers}",
        verdict.file, verdict.rule
    )
}
