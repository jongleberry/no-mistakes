use no_mistakes::check_ratchet::advisories::SqlFingerprints;
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::postgres::{SqlObligationVerdict, SqlVerdictStatus};
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::codebase::ts_source::{byte_offset_to_line, SourceStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) fn merge_sql(
    advisories: &mut Vec<RuleFinding>,
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    verdicts: &[SqlObligationVerdict],
    mut baselines: Option<&mut SqlFingerprints>,
) {
    let mut groups = BTreeMap::new();
    for verdict in verdicts.iter().filter(|verdict| {
        verdict.advisory
            && verdict.status != SqlVerdictStatus::ProvenClear
            && !verdict.residual_reasons.is_empty()
    }) {
        // Keep the original call span: branch origins and equal display lines do
        // not identify an executor invocation. Applications/profiles stay distinct.
        groups
            .entry((
                &verdict.profile,
                &verdict.rule,
                &verdict.application,
                &verdict.file,
                verdict.span,
                (matches!(
                    verdict.subcheck.as_str(),
                    "materialized-body" | "narrower-partial-twin"
                ) || proved_shape_advice(verdict))
                .then_some(&verdict.residual_reasons),
            ))
            .or_insert_with(Vec::new)
            .push(verdict);
    }
    let added = !groups.is_empty();
    // Equal display messages retain the group order used by the baseline digest queue.
    for rows in groups.into_values() {
        let finding = finding(root, sources, facts, &rows);
        if let Some(baselines) = baselines.as_deref_mut() {
            let digest = no_mistakes::codebase::postgres_analysis::hooks().ratchet_sql_digest;
            let statements: BTreeSet<_> = rows
                .iter()
                .filter_map(|row| digest(root, facts, row))
                .collect();
            let reasons: BTreeSet<_> = rows.iter().flat_map(|row| &row.residual_reasons).collect();
            let checks: BTreeSet<_> = rows
                .iter()
                .map(|row| format!("{}:{:?}", row.subcheck, row.status))
                .collect();
            let owners: BTreeSet<_> = rows
                .iter()
                .flat_map(|row| facts.baseline_advisory_owners(row))
                .collect();
            if owners.is_empty() {
                let parts = (!statements.is_empty()).then(|| statements.iter().chain(&checks));
                let legacy = (!statements.is_empty())
                    .then(|| statements.iter().chain(reasons).chain(&checks));
                baselines.remember(&finding, parts, legacy);
            } else {
                baselines.remember_owners(
                    root,
                    &finding,
                    owners.into_iter().map(|((p, _, _), d, l)| (p, d, l)),
                    checks.iter().map(String::as_str),
                    reasons.into_iter().chain(&checks).map(String::as_str),
                );
            }
        }
        advisories.push(finding);
    }
    if added {
        advisories.sort_by(|a, b| {
            (&a.file, a.line, &a.rule, &a.message).cmp(&(&b.file, b.line, &b.rule, &b.message))
        });
    }
}

fn finding(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    rows: &[&SqlObligationVerdict],
) -> RuleFinding {
    let verdict = rows[0];
    let line = facts
        .prepared_low_sql_display_line(root, verdict)
        .unwrap_or_else(|| {
            sources
                .read_path(&no_mistakes::config::resolve(root, verdict.file.as_ref()))
                .ok()
                .map(|source| byte_offset_to_line(&source, verdict.span.0 as usize) as usize)
                .unwrap_or(1)
        });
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
    let prefix = rows
        .iter()
        .filter_map(|row| row.known_prefix.as_ref())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|text| {
            format!(
                "; known SQL prefix {:?}",
                text.chars().take(160).collect::<String>()
            )
        })
        .collect::<String>();
    let helper_lines = rows
        .iter()
        .flat_map(|row| row.helper_lines.iter().copied())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let helpers = if helper_lines.is_empty() {
        String::new()
    } else {
        format!("; helper lines {helper_lines:?}")
    };
    let application = verdict
        .application
        .as_ref()
        .map_or_else(String::new, |app| {
            app.name.as_ref().map_or_else(
                || format!(" application #{}", app.index),
                |name| format!(" application {name:?} (#{})", app.index),
            )
        });
    let complete_policy_advice = (verdict.rule
        == no_mistakes::codebase::rules::postgres_lock_written_rows_only::RULE_ID
        || (verdict.rule == no_mistakes::codebase::rules::postgres_bounded_statements::RULE_ID
            && rows.iter().all(|row| {
                matches!(
                    row.subcheck.as_str(),
                    "materialized-body" | "column-bounds-evidence"
                )
            }))
        || (verdict.rule == no_mistakes::codebase::rules::postgres_redundant_index::RULE_ID
            && rows
                .iter()
                .all(|row| row.subcheck == "narrower-partial-twin"))
        || rows.iter().all(|row| proved_shape_advice(row)))
        && rows
            .iter()
            .all(|row| row.status == SqlVerdictStatus::Violation);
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
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: verdict.rule.clone(),
        file: verdict.file.clone(),
        line,
        message: format!(
            "{}:{line}: {}{application} {outcome} {checks}: {reasons}{prefix}{helpers}",
            verdict.file, verdict.rule
        ),
        import: None,
        target: Some(checks),
    }
}

fn proved_shape_advice(verdict: &SqlObligationVerdict) -> bool {
    verdict.rule == no_mistakes::codebase::rules::postgres_sql_shape_policy::RULE_ID
        && matches!(
            verdict.subcheck.as_str(),
            "vacuous-not-null-or" | "upsert-overwrites-all"
        )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
