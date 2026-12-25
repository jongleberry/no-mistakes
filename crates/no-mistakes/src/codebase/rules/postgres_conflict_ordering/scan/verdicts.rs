use super::{has_safe_variant_directive, CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{
    combine_sql_verdicts, sql_evidence_for_call, EmbeddedSqlFileFacts, EmbeddedSqlKind,
    SchemaCatalog, SqlEvidenceKind, SqlObligationVerdict, SqlResidualReason, SqlStatementFileFacts,
    SqlVerdictStatus,
};
use crate::fx::FxHashMap;
use no_mistakes_postgres_rules::conflict_ordering::verdicts::judge;
use no_mistakes_postgres_rules::lock_reason::SourceWaiver;

pub(super) fn record(
    file: &str,
    waivers: &[SourceWaiver],
    embedded: &EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
    catalog: &SchemaCatalog,
    prepared: &FxHashMap<(usize, usize), &SqlStatementFileFacts>,
    facts: &dyn SqlFactContext,
) {
    if !facts.wants_sql_verdicts() {
        return;
    }
    for (call_index, original) in embedded.calls.iter().enumerate() {
        let exempt = has_safe_variant_directive(
            waivers[call_index].whole(),
            original.sql_text.as_deref().unwrap_or_default(),
            &opts.safe_directive,
        );
        let mut statuses = Vec::new();
        let mut residual_reasons = Vec::new();
        let mut positive_survives_unknown = false;
        for (version_index, version) in original.statement_calls().enumerate() {
            let safe = has_safe_variant_directive(
                waivers[call_index].version(version_index),
                version.sql_text.as_deref().unwrap_or_default(),
                &opts.safe_directive,
            );
            let judgment = judge(
                file,
                safe,
                &version,
                prepared.get(&(call_index, version_index)).copied(),
                catalog,
            );
            positive_survives_unknown |= judgment.status == SqlVerdictStatus::Violation
                && (judgment.survives_unknown || !version.variants.is_empty());
            statuses.push(judgment.status);
            if let Some(reason) = judgment.reason {
                residual_reasons.push(reason.code().to_string());
            }
        }
        let exhaustive = exempt
            || !original.variants_truncated()
                && (original.kind != EmbeddedSqlKind::Dynamic || !original.variants.is_empty());
        if !exhaustive {
            residual_reasons.push(SqlResidualReason::OpaqueSqlTail.code().to_string());
        }
        residual_reasons.sort();
        residual_reasons.dedup();
        let status = if exempt {
            SqlVerdictStatus::ProvenClear
        } else {
            combine_sql_verdicts(&statuses, exhaustive, positive_survives_unknown)
        };
        if original.variants_truncated()
            && opts.advise_unanalyzable
            && !exempt
            && status == SqlVerdictStatus::Violation
        {
            facts.record_sql_advisory(SqlObligationVerdict {
                profile: opts.embedded.clone(),
                rule: RULE_ID.to_string(),
                application: None,
                subcheck: "canonical-conflict-order-residual".to_string(),
                file: file.to_string(),
                span: embedded.call_spans[call_index],
                status: SqlVerdictStatus::Abstain,
                advisory: true,
                evidence: None,
                known_prefix: original.sql_text.clone(),
                helper_lines: Vec::new(),
                residual_reasons: vec![SqlResidualReason::OpaqueSqlTail.code().to_string()],
            });
        }
        facts.record_sql_verdict(SqlObligationVerdict {
            profile: opts.embedded.clone(),
            rule: RULE_ID.to_string(),
            application: None,
            subcheck: "canonical-conflict-order".to_string(),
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
            residual_reasons,
        });
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod allocation_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod projection_tests;
