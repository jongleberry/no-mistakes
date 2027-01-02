//! Preserve the executor position before per-rule findings are deduplicated.
use no_mistakes_core::codebase::check_facts::{QueryApplication, SqlFactContext};
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts, SqlResidualReason};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(crate) fn unread(
    facts: &dyn SqlFactContext,
    file: &EmbeddedSqlFileFacts,
    index: usize,
    finding: RuleFinding,
) -> RuleFinding {
    let call = &file.calls[index];
    let reason = unread_reason(call);
    let span = file
        .call_spans
        .get(index)
        .copied()
        .unwrap_or(call.execution_range);
    record(facts, span, reason, finding)
}

pub(crate) fn unread_reason(call: &EmbeddedSqlCall) -> SqlResidualReason {
    if call.variants_truncated() {
        SqlResidualReason::SqlVariantsTruncated
    } else {
        SqlResidualReason::OpaqueSqlTail
    }
}

pub(crate) fn recovery(
    facts: &dyn SqlFactContext,
    call: &EmbeddedSqlCall,
    span: (u32, u32),
    finding: &mut RuleFinding,
) {
    let reason = if call.is_unanalyzable() {
        unread_reason(call)
    } else {
        SqlResidualReason::InvalidSql
    };
    facts.prepared().record_query_gap(
        finding,
        span,
        reason,
        &QueryApplication::indexed(facts.application_index().unwrap_or_default()),
        String::new(),
    );
}

pub(crate) fn record(
    facts: &dyn SqlFactContext,
    span: (u32, u32),
    reason: SqlResidualReason,
    mut finding: RuleFinding,
) -> RuleFinding {
    facts.prepared().record_query_gap(
        &mut finding,
        span,
        reason,
        &QueryApplication::indexed(facts.application_index().unwrap_or_default()),
        String::new(),
    );
    finding
}

/// Deduplication may move an invalid statement to a helper or a suppressed call.
/// Attach the executor only when the reported row belongs to its own source.
pub(crate) fn invalid(
    facts: &dyn SqlFactContext,
    file: &no_mistakes_postgres_engine::SqlStatementFileFacts,
    row: &mut RuleFinding,
    source: &str,
) {
    if let Some(span) = file.parse_failure_call.filter(|_| row.file == source) {
        facts.prepared().record_query_gap(
            row,
            span,
            SqlResidualReason::InvalidSql,
            &QueryApplication::indexed(facts.application_index().unwrap_or_default()),
            String::new(),
        );
    }
}

/// Record only the parse failures that retained their original owner after
/// variant attribution, before line-level sorting collapses identical rows.
pub(crate) fn invalid_since(
    facts: &dyn SqlFactContext,
    file: &no_mistakes_postgres_engine::SqlStatementFileFacts,
    source: &str,
    findings: &mut crate::PostgresFindings,
    start: usize,
) {
    for row in &mut findings.0[start..] {
        invalid(facts, file, &mut row.finding, source);
    }
}
