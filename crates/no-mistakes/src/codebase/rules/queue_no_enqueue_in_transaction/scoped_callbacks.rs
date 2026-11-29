use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::extract::ScopedHandle;

pub(super) type SynchronousCallbacks = FxHashMap<CallableId, (Option<CallableId>, u32)>;

pub(super) fn collect(facts: &TsFileFacts) -> SynchronousCallbacks {
    let flow = &facts.value_flow;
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

pub(super) fn validate_captures(
    handle: &ScopedHandle,
    end: u32,
    callbacks: &SynchronousCallbacks,
) -> Result<(), &'static str> {
    if handle
        .captured_callers
        .iter()
        .any(|callback| !within_lifetime(*callback, handle, end, callbacks))
    {
        return Err("transaction handle escapes or may close outside the straight-line scope; keep the handle local and await commit or rollback directly");
    }
    Ok(())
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
