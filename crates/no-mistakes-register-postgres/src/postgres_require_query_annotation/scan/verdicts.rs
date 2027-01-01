use super::{literal_helpers, CompiledOptions, RULE_ID};
use crate::postgres::{EmbeddedSqlFileFacts, SqlObligationVerdict};
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, SqlFactContext};
use no_mistakes_postgres_rules::require_query_annotation::evaluate;
use std::path::Path;

pub(super) fn record(
    file: &str,
    embedded: &EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
    facts: &dyn SqlFactContext,
    invalid: &no_mistakes_core::fx::FxHashSet<(usize, usize)>,
    prepared: &CheckFactMap,
    path: &Path,
) {
    for (call_index, (call, span)) in embedded.calls.iter().zip(&embedded.call_spans).enumerate() {
        let (status, evidence, residual_reasons, known_prefix) =
            super::head_verdict(prepared, path, opts, *span).unwrap_or_else(|| {
                evaluate(
                    call,
                    |index| !invalid.contains(&(call_index, index)),
                    || super::trusted_append::accepts(prepared, path, call, *span),
                    || prepared.query_annotation_prefix(path, &opts.embedded, *span),
                    || prepared.proven_query_annotation_prefix(path, &opts.embedded, *span),
                )
            });
        let invalid_composed = residual_reasons
            .iter()
            .any(|reason| reason == "invalid-composed-sql");
        let advisory = !super::loop_carried::proves_missing(prepared, path, opts, *span)
            && literal_helpers::advisory(prepared, path, opts, *span)
            && !invalid_composed
            && !call.variants_truncated();
        facts.record_sql_verdict(SqlObligationVerdict {
            profile: opts.embedded.clone(),
            rule: RULE_ID.to_string(),
            application: None,
            subcheck: "leading-annotation".to_string(),
            file: file.to_string(),
            span: *span,
            status,
            advisory,
            evidence,
            known_prefix,
            helper_lines: embedded
                .imported_call_lines
                .get(span)
                .cloned()
                .unwrap_or_default(),
            residual_reasons,
        });
    }
}

#[cfg(test)]
mod tests;
