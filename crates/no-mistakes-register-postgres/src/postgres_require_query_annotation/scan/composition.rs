//! Parse diagnostics preserve independently decidable annotation-head findings.
use super::RULE_ID;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::postgres::{
    EmbeddedSqlFileFacts, EmbeddedSqlOptions, SqlObligationVerdict, SqlStatementFileFacts,
    SqlVerdictStatus,
};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};

pub(super) fn diagnostics(
    file: &str,
    embedded: &EmbeddedSqlFileFacts,
    profile: &EmbeddedSqlOptions,
    statements: &FxHashMap<(usize, usize), &SqlStatementFileFacts>,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &dyn SqlFactContext,
    observer: Option<&no_mistakes_core::diagnostics::InvocationObserver>,
) -> FxHashSet<(usize, usize)> {
    let mut invalid = FxHashSet::default();
    for (call_index, (call, span)) in embedded.calls.iter().zip(&embedded.call_spans).enumerate() {
        let mut skipped = 0;
        let append_composed = call
            .variants
            .iter()
            .any(|variant| !variant.append_sites.is_empty());
        for (variant_index, variant) in call.variants.iter().enumerate() {
            if append_composed
                && statements
                    .get(&(call_index, variant_index))
                    .is_some_and(|statement| statement.parse_failed)
            {
                // The recovered text is complete even when SQL parsing fails.
                // Skip SQL-semantic analysis, but keep a definite missing head.
                if !no_mistakes_core::codebase::postgres::sql_requires_query_annotation(
                    &variant.sql_text,
                ) {
                    invalid.insert((call_index, variant_index));
                }
                skipped += 1;
            }
        }
        if skipped == 0 && !call.variants_truncated() {
            continue;
        }
        if let Some(observer) = observer {
            observer.increment("postgres.sql.variants_skipped_invalid", skipped);
        }
        if let Some(sink) = &facts.prepared().baseline_sql_gaps {
            let exemption = sources
                .suppressions_for_path(&embedded.path)
                .and_then(|index| index.line_reason(RULE_ID, call.line, true))
                .map(|(reason, directive)| {
                    sink.consumed.lock().unwrap().insert(
                        no_mistakes_core::codebase::rules::disable_directive_audit::ConsumedDisableDirective {
                            source_file: file.into(),
                            rule: RULE_ID.into(),
                            directive,
                        },
                    );
                    reason
                });
            facts.prepared().record_baseline_sql_gap_with_exemption(
                &embedded.path,
                *span,
                call.line,
                (profile, false),
                call.sql_text
                    .iter()
                    .chain(call.variants.iter().map(|variant| &variant.sql_text))
                    .map(String::as_str),
                exemption,
            );
            continue;
        }
        let mut reasons = Vec::new();
        if skipped != 0 {
            reasons.push(format!("{skipped} invalid composed SQL variant(s) skipped; validate generated SQL in consumer tests"));
        }
        if call.variants_truncated() {
            reasons.push("SQL append variants truncated at the per-site exploration bound (cap or loop iterations); explored variants were still checked".to_string());
        }
        facts.record_sql_advisory(SqlObligationVerdict {
            profile: profile.clone(),
            rule: RULE_ID.to_string(),
            application: None,
            subcheck: "sql-composition".to_string(),
            file: file.to_string(),
            span: *span,
            status: SqlVerdictStatus::Abstain,
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: reasons,
        });
    }
    invalid
}
