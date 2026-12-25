use super::{evaluate_versions, CompiledOptions, RULE_ID};
use crate::lock_reason::SourceWaiver;
use no_mistakes_postgres_engine::{
    EmbeddedSqlFileFacts, EmbeddedSqlKind, SchemaCatalog, SqlEvidenceKind, SqlObligationVerdict,
    SqlResidualReason, SqlStatementFileFacts, SqlVerdictStatus,
};
pub struct VerdictPolicy {
    pub combine: fn(&[SqlVerdictStatus], bool, bool) -> SqlVerdictStatus,
    pub evidence: fn(
        &no_mistakes_postgres_engine::EmbeddedSqlCall,
        SqlVerdictStatus,
    ) -> Option<SqlEvidenceKind>,
}

pub fn record<'a>(
    (file, waivers): (&str, &[SourceWaiver]),
    embedded: &EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    lookup: impl Fn(usize, usize) -> Option<&'a SqlStatementFileFacts>,
    policy: VerdictPolicy,
    record: impl Fn(SqlObligationVerdict),
) {
    let checks = if catalog.is_some_and(|catalog| !catalog.is_migration_only()) {
        &["row-lock-order", "catalog-key-order"][..]
    } else {
        &["row-lock-order"][..]
    };
    for (call_index, original) in embedded.calls.iter().enumerate() {
        let (exempt, versions) = evaluate_versions(
            &waivers[call_index],
            embedded,
            call_index,
            opts,
            catalog,
            checks,
            |index| lookup(call_index, index),
        );
        for (check_index, check) in checks.iter().enumerate() {
            let mut reasons = Vec::new();
            let statuses = versions
                .iter()
                .map(|version| {
                    let judgment = &version[check_index];
                    if let Some(reason) = judgment.reason {
                        reasons.push(reason.code().to_string());
                    }
                    judgment.status
                })
                .collect::<Vec<_>>();
            let exhaustive = exempt
                || !original.variants_truncated()
                    && (original.kind != EmbeddedSqlKind::Dynamic || !original.variants.is_empty());
            if !exhaustive {
                reasons.push(SqlResidualReason::OpaqueSqlTail.code().to_string());
            }
            reasons.sort();
            reasons.dedup();
            let status = if exempt {
                SqlVerdictStatus::ProvenClear
            } else {
                (policy.combine)(&statuses, exhaustive, false)
            };
            record(SqlObligationVerdict {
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
                    (policy.evidence)(original, status)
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
