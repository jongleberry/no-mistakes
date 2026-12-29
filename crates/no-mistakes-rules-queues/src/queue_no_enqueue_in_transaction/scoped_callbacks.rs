use super::host::TransactionFileFacts;
use no_mistakes_ts_facts::extract::{CallableId, ScopedHandle, ValueExpression};
use no_mistakes_ts_facts::fx::FxHashMap;

pub(super) type SynchronousCallbacks = FxHashMap<CallableId, (Option<CallableId>, u32)>;

pub(super) fn collect(facts: TransactionFileFacts<'_>) -> SynchronousCallbacks {
    let flow = facts.value_flow;
    let mut callbacks = FxHashMap::default();
    if !flow
        .scoped_handles
        .starts
        .values()
        .any(|handle| !handle.captured_callers.is_empty())
    {
        return callbacks;
    }
    for call in &flow.calls {
        if call.bound
            || flow.deferred_calls.contains(&call.offset)
            || matches!(&call.callee, ValueExpression::Member(_, method) if matches!(method.as_str(), "then" | "catch" | "finally" | "fromAsync"))
        {
            continue;
        }
        let Some(Some(slots)) = facts.builtin_callback_calls.get(&(call.offset, call.end)) else {
            continue;
        };
        for &slot in *slots {
            if call.spread_at.is_some_and(|spread| spread <= slot) {
                break;
            }
            if let Some(ValueExpression::Callable(id)) = call.arguments.get(slot) {
                if !flow.async_callables.contains(id) && !flow.generator_callables.contains(id) {
                    callbacks.insert(*id, (call.context, call.offset));
                }
            }
        }
    }
    callbacks
}

pub(super) fn exclude_deferred_captures(
    handle: &ScopedHandle,
    end: u32,
    callbacks: &SynchronousCallbacks,
    excluded: &mut Vec<std::ops::Range<u32>>,
) {
    for (&callback, ranges) in &handle.captured_callers {
        if !within_lifetime(callback, handle, end, callbacks) {
            excluded.extend_from_slice(ranges);
        }
    }
}

fn within_lifetime(
    callback: CallableId,
    handle: &ScopedHandle,
    mut end: u32,
    callbacks: &SynchronousCallbacks,
) -> bool {
    let mut current = Some(callback);
    while current != handle.owner {
        let Some(&(parent, offset)) = current.and_then(|id| callbacks.get(&id)) else {
            return false;
        };
        if offset < handle.after_begin || offset >= end {
            return false;
        }
        end = offset;
        current = parent;
    }
    true
}
