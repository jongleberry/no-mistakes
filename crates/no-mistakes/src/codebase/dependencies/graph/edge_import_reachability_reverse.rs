pub(crate) fn dynamic_import_reachers(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    calls: &[FunctionCall],
) -> HashSet<crate::codebase::dependencies::extract::CallableId> {
    use crate::codebase::dependencies::extract::{CallTargetIdentity, InvocationKind};

    let mut seeds: HashSet<_> = facts
        .imports
        .iter()
        .filter(|import| import.kind == ImportKind::Dynamic && !import.computed)
        .filter_map(|import| import.function_scope_id)
        .collect();
    if seeds.is_empty() {
        return seeds;
    }
    seeds.extend(facts.unknown_calls.iter().filter_map(|call| call.caller_id));

    let known_scopes = known_function_scopes(facts, calls);
    let index = CallableFileIndex::from_facts(facts);
    let mut reverse: HashMap<
        crate::codebase::dependencies::extract::CallableId,
        Vec<crate::codebase::dependencies::extract::CallableId>,
    > = HashMap::new();
    for &(caller, callee) in &facts.immediate_calls {
        if let Some(caller) = caller {
            reverse.entry(callee).or_default().push(caller);
        }
    }
    for call in calls {
        if call.target_identity == CallTargetIdentity::Unknown {
            if let Some(caller) = call.caller_id {
                seeds.insert(caller);
            }
        }
        if call.is_callback
            && call.invocation == InvocationKind::Callback
            && facts.callback_arguments.binary_search(&call.offset).is_err()
        {
            continue;
        }
        let Some(callee) = reachable_callee_scope(facts, call, &known_scopes, &index) else {
            continue;
        };
        if let Some(caller) = call.caller_id {
            reverse.entry(callee).or_default().push(caller);
        }
    }

    let mut reached = seeds.iter().copied().collect::<HashSet<_>>();
    let mut pending = seeds.into_iter().collect::<Vec<_>>();
    while let Some(callee) = pending.pop() {
        let Some(callers) = reverse.get(&callee) else {
            continue;
        };
        for caller in callers {
            if reached.insert(*caller) {
                pending.push(*caller);
            }
        }
    }
    reached
}
