use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{
    combine_sql_verdicts, sql_evidence_for_call, EmbeddedSqlFileFacts, EmbeddedSqlKind,
    SchemaCatalog, SqlEvidenceKind, SqlObligationVerdict, SqlStatementFileFacts, SqlVerdictStatus,
};
use no_mistakes_postgres_rules::lock_ordering::{evaluate_versions, CompiledOptions, RULE_ID};

pub(super) fn record(
    file: &str,
    source: &str,
    embedded: &EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    statements: Option<&[SqlStatementFileFacts]>,
    facts: &dyn SqlFactContext,
) {
    let prepared = statements
        .map(crate::codebase::rules::index_sql_variants)
        .unwrap_or_default();
    let checks = if catalog.is_some_and(|catalog| !catalog.is_migration_only()) {
        &["row-lock-order", "catalog-key-order"][..]
    } else {
        &["row-lock-order"][..]
    };
    for (call_index, original) in embedded.calls.iter().enumerate() {
        let (exempt, versions) = evaluate_versions(
            source,
            embedded,
            call_index,
            opts,
            catalog,
            checks,
            |index| prepared.get(&(call_index, index)).copied(),
        );
        for (check_index, check) in checks.iter().enumerate() {
            let mut reasons = Vec::new();
            let statuses = versions
                .iter()
                .map(|version| {
                    let judgment = &version[check_index];
                    if let Some(reason) = judgment.reason {
                        reasons.push(reason.to_string());
                    }
                    judgment.status
                })
                .collect::<Vec<_>>();
            let exhaustive = exempt
                || !original.variants_truncated()
                    && (original.kind != EmbeddedSqlKind::Dynamic || !original.variants.is_empty());
            if !exhaustive {
                reasons.push("opaque-sql-tail".to_string());
            }
            reasons.sort();
            reasons.dedup();
            let status = if exempt {
                SqlVerdictStatus::ProvenClear
            } else {
                combine_sql_verdicts(&statuses, exhaustive, false)
            };
            facts.record_sql_verdict(SqlObligationVerdict {
                profile: opts.embedded.clone(),
                rule: RULE_ID.to_string(),
                application: None,
                subcheck: (*check).to_string(),
                file: file.to_string(),
                span: embedded.call_spans[call_index],
                status,
                advisory: opts.advise_unanalyzable,
                evidence: if exempt {
                    Some(SqlEvidenceKind::PolicyExemption)
                } else {
                    sql_evidence_for_call(original, status)
                },
                known_prefix: original
                    .is_unanalyzable()
                    .then(|| original.sql_text.clone())
                    .flatten(),
                helper_lines: embedded
                    .imported_call_lines
                    .get(&embedded.call_spans[call_index])
                    .cloned()
                    .unwrap_or_default(),
                residual_reasons: reasons,
            });
        }
    }
}
