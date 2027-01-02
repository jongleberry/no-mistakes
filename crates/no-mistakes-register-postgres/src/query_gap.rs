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

fn unread_reason(call: &EmbeddedSqlCall) -> SqlResidualReason {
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
    finding: &RuleFinding,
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
        &QueryApplication::scanned(facts),
        String::new(),
    );
}

pub(crate) fn record(
    facts: &dyn SqlFactContext,
    span: (u32, u32),
    reason: SqlResidualReason,
    finding: RuleFinding,
) -> RuleFinding {
    facts.prepared().record_query_gap(
        &finding,
        span,
        reason,
        &QueryApplication::scanned(facts),
        String::new(),
    );
    finding
}
