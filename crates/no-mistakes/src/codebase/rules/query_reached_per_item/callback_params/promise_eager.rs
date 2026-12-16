// A private function before suspension with only direct module calls cannot run
// after module evaluation. Use the last such call to cover all invocations.
fn eager_offset(ts: &TsFileFacts, id: CallableId, end: u32) -> Option<u32> {
    let flow = &ts.value_flow;
    let (_, name, _) = ts
        .callable_bindings
        .iter()
        .find(|(scope, _, owner)| *scope == 0 && *owner == id)?;
    if flow.generator_callables.contains(&id)
        || (flow.async_callables.contains(&id)
            && flow
                .callbacks
                .first_await_end
                .get(&id)
                .is_none_or(|first| *first < end))
        || ts.exported_bindings.iter().any(|b| b.local == *name)
        || flow
            .callable_value_uses
            .as_ref()
            .and_then(|uses| uses.get(&0))
            .is_some_and(|uses| uses.contains(name))
        || is_reassigned_local(ts, name, 0)
    {
        return None;
    }
    let mut last = None;
    for call in flow.calls.iter().filter(|call| call.source_callee == *name) {
        if call.context.is_some()
            || call.bound
            || !matches!(&call.callee, ValueExpression::Named { scope: Some(0), .. })
        {
            return None;
        }
        last = Some(call.end.max(last.unwrap_or(0)));
    }
    // A static sibling may run while the calling module is suspended.
    last.filter(|offset| flow.callbacks.promise_resolve.first_top_level_await
        .is_none_or(|boundary| *offset <= boundary))
}
