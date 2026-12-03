use super::super::super::{EmbeddedSqlCall, EmbeddedSqlFileFacts};
use super::super::types::PendingRelativeSpan;

pub(super) fn transaction_calls(
    facts: &mut EmbeddedSqlFileFacts,
) -> impl Iterator<Item = &mut EmbeddedSqlCall> {
    facts
        .calls
        .iter_mut()
        .chain(
            facts
                .pending_imported
                .iter_mut()
                .map(|pending| &mut pending.template),
        )
        .chain(
            facts
                .imported_lock_helpers
                .iter_mut()
                .map(|invocation| &mut invocation.call),
        )
}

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
            call.forget_transaction();
        }
    }
}

pub(super) fn mark_proven_helper_definitions(
    facts: &mut EmbeddedSqlFileFacts,
    promoted: &[(super::PendingRelativeCall, (u32, u32))],
) {
    let definitions: crate::fx::FxHashSet<_> = promoted
        .iter()
        .filter_map(|(pending, _)| pending.call.local_lock_helper_offset)
        .collect();
    if !definitions.is_empty() {
        for (call, (start, _)) in facts.calls.iter_mut().zip(&facts.call_spans) {
            call.helper_definition |= definitions.contains(start);
        }
    }
}
