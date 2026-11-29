use super::super::super::EmbeddedSqlCall;
use super::super::types::PendingRelativeSpan;

pub(super) fn clear_unproven_transactions<'a>(
    calls: impl Iterator<Item = &'a mut EmbeddedSqlCall>,
    spans: &[PendingRelativeSpan],
    kept: &[bool],
) {
    let rejected: crate::fx::FxHashSet<_> = spans
        .iter()
        .filter(|span| !super::kept_owner(kept, &span.owners))
        .map(|span| span.start)
        .collect();
    if rejected.is_empty() {
        return;
    }
    for call in calls {
        if call.transaction_id.is_some_and(|id| rejected.contains(&id)) {
            call.transaction_id = None;
            call.transaction_line = None;
            call.transaction_isolation = Default::default();
            call.executor_transaction_known = false;
        }
    }
}
