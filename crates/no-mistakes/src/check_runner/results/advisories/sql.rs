mod baseline;
mod message;
mod test_input;
pub(crate) use message::rule_text::unparsed_sql;

use no_mistakes::check_ratchet::advisories::SqlFingerprints;
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::postgres::{SqlObligationVerdict, SqlResidualReason, SqlVerdictStatus};
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::codebase::ts_source::{byte_offset_to_line, SourceStore};
use no_mistakes::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[doc(hidden)]
pub fn merge_sql(
    advisories: &mut Vec<RuleFinding>,
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    config: &NoMistakesConfig,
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
    let mut applications = BTreeMap::new();
    // Equal display messages retain the group order used by the baseline digest queue.
    for rows in groups.into_values() {
        let rules = applications
            .entry(rows[0].rule.as_str())
            .or_insert_with(|| config.rule_applications(&rows[0].rule));
        let multiple = rules.len() > 1;
        let (mut finding, legacy_message) = finding(root, sources, facts, &rows, multiple);
        let input = test_input::describe(root, sources, rows[0]);
        finding.message.push_str(&input);
        if let Some(baselines) = baselines.as_deref_mut() {
            baseline::record(root, facts, &rows, &finding, &legacy_message, baselines);
        }
        if let Some(reason) = query_reason(&finding, &rows) {
            let helpers = message::format_helpers(&rows);
            facts.record_query_gap(
                &finding,
                rows[0].span,
                reason,
                &crate::codebase::check_facts::QueryApplication::verdict(
                    message::application_prefix(rows[0], multiple),
                    rows[0]
                        .application
                        .as_ref()
                        .filter(|_| multiple)
                        .and_then(|app| rules.get(app.index))
                        .map(|rule| rule.with_message(String::new())),
                ),
                message::format_known_prefix(&rows, true) + &helpers + &input,
            );
        }
        advisories.push(finding);
    }
    if added {
        advisories.sort_by(|a, b| {
            (&a.file, a.line, &a.rule, &a.message).cmp(&(&b.file, b.line, &b.rule, &b.message))
        });
    }
}

// Only combine gaps about the query text itself. A proven violation, a
// catalog question or any additional explanation still needs its own row.
fn query_reason(
    finding: &RuleFinding,
    rows: &[&SqlObligationVerdict],
) -> Option<SqlResidualReason> {
    use SqlResidualReason::{InvalidSql, OpaqueSqlTail, SqlVariantsTruncated};
    let first = rows[0];
    if crate::check_runner::parse_sites::sql_file(finding)
        || rows.iter().any(|r| r.status != SqlVerdictStatus::Abstain)
    {
        return None;
    }
    let mut reason = None;
    for raw in rows.iter().flat_map(|row| &row.residual_reasons) {
        let next = match raw.as_str() {
            "opaque-sql-tail" | "unresolved-sql-fragment" => OpaqueSqlTail,
            "invalid-sql" => InvalidSql,
            "sql-variants-truncated" => SqlVariantsTruncated,
            "executed SQL is not statically recoverable, so configured SQL count shapes cannot be counted completely" if first.rule == "postgres-catalog-counts" => OpaqueSqlTail,
            "executed SQL could not be parsed completely, so configured SQL count shapes may be missing" if first.rule == "postgres-catalog-counts" => InvalidSql,
            _ => return None,
        };
        if reason.replace(next).is_some_and(|old| old != next) {
            return None;
        }
    }
    reason
}

fn finding(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    rows: &[&SqlObligationVerdict],
    multiple_applications: bool,
) -> (RuleFinding, String) {
    let verdict = rows[0];
    let line = (no_mistakes::codebase::postgres_analysis::hooks().prepared_low_sql_display_line)(
        facts, root, verdict,
    )
    .unwrap_or_else(|| {
        let path = no_mistakes::config::resolve(root, verdict.file.as_ref());
        reread_source(sources, &path)
            .map(|source| byte_offset_to_line(&source, verdict.span.0 as usize) as usize)
            .unwrap_or(1)
    });
    let checks = rows
        .iter()
        .map(|row| row.subcheck.as_str())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ");
    let complete_policy_advice = is_complete_policy_advice(verdict, rows);
    let rendered = message::format_advisory(
        verdict,
        rows,
        line,
        multiple_applications,
        complete_policy_advice,
    );
    let legacy = message::legacy_message(verdict, rows, line, complete_policy_advice);
    (
        RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: verdict.rule.clone(),
            file: verdict.file.clone(),
            line,
            message: rendered,
            import: None,
            target: Some(checks),
        },
        legacy,
    )
}

fn is_complete_policy_advice(
    verdict: &SqlObligationVerdict,
    rows: &[&SqlObligationVerdict],
) -> bool {
    (verdict.rule == no_mistakes::codebase::rules::postgres_lock_written_rows_only::RULE_ID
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
            .all(|row| row.status == SqlVerdictStatus::Violation)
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
