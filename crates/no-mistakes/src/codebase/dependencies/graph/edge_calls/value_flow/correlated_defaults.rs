fn stable_initializer<'a>(
    index: &'a CallableFileIndex,
    expression: &ValueExpression,
) -> Option<&'a ValueExpression> {
    let ValueExpression::Named {
        scope: Some(scope),
        name,
        context,
        ..
    } = expression
    else {
        return None;
    };
    let binding = scoped_name(&index.values.bindings, *scope, name)?;
    (binding.immutable
        && binding.owner == *context
        && binding.invalidated_at.is_none()
        && binding.mutation_contexts.is_empty())
    .then_some(&binding.value)
}

// Compare projections by lexical binding identity. Equal-length choices on
// unrelated objects cannot justify eliminating a default.
fn supplied_on_target_branch(
    flow: &mut ValueFlowResolution<'_, '_>,
    index: &CallableFileIndex,
    site: &ResolvedCallSite,
    call: &ValueCall,
    callee: &FlowValue,
    target: (&std::path::Path, CallableId),
    (slot, path): (usize, &[(String, Option<ValueExpression>)]),
) -> bool {
    let [(key, _)] = path else { return false };
    if call.spread_at.is_some() || call.bound {
        return false;
    }
    let Some(ValueExpression::Member(root, _)) = stable_initializer(index, &call.callee) else {
        return false;
    };
    let Some(origin @ ValueExpression::Nullish(_, _)) = stable_initializer(index, root) else {
        return false;
    };
    let Some(ValueExpression::Object(fields, _)) = call.arguments.get(slot) else {
        return false;
    };
    let Some(ValueExpression::Nullish(read, fallback)) = fields.get(key) else {
        return false;
    };
    let ValueExpression::Member(other, member) = read.as_ref() else {
        return false;
    };
    if !matches!(fallback.as_ref(), ValueExpression::Undefined)
        || !stable_initializer(index, other).is_some_and(|rhs| std::ptr::eq(origin, rhs))
    {
        return false;
    }
    let ValueExpression::Named {
        scope: Some(scope),
        name,
        offset,
        ..
    } = other.as_ref()
    else {
        return false;
    };
    let Some(ts) = flow.facts.get_ts_facts(&site.file) else {
        return false;
    };
    let values = &ts.value_flow;
    // A private fallback is reachable through an escaped receiver. Require
    // exactly the callee and argument reads, even across closure boundaries.
    let ValueExpression::Named { offset: callee_read, .. } = root.as_ref() else {
        return false;
    };
    if !values.callbacks.paired_object_reads.get(scope)
        .and_then(|names| names.get(name))
        .is_some_and(|reads| reads.as_slice() == [*callee_read, *offset])
    {
        return false;
    }
    if [
        &values.receiver_mutations,
        &values.possible_receiver_mutations,
    ]
    .into_iter()
    .flatten()
    .any(|writes| {
        writes
            .get(scope)
            .is_some_and(|names| names.contains_key(name))
    }) {
        return false;
    }
    let FlowValue::Choice(targets) = callee.executor() else {
        return false;
    };
    let receiver = flow.value(&site.file, other);
    let FlowValue::Choice(branches) = receiver.executor() else {
        return false;
    };
    if branches.len() != targets.len() {
        return false;
    }
    branch_supplies_member(flow, target, targets, branches, member)
}

fn branch_supplies_member(
    flow: &mut ValueFlowResolution<'_, '_>,
    target: (&std::path::Path, CallableId),
    targets: &[FlowValue],
    branches: &[FlowValue],
    member: &str,
) -> bool {
    let mut matched = false;
    for (candidate, branch) in targets.iter().zip(branches) {
        if matches_target(candidate.executor(), target, flow.indexes, flow.facts) {
            matched = true;
            if !matches!(branch, FlowValue::Object { .. })
                || flow.member_value(branch.clone(), member).may_be_nullish()
            {
                return false;
            }
        } else if matches!(candidate.executor(), FlowValue::Unknown) {
            // Only a private function used solely in the paired object is
            // unavailable to an unresolved override.
            let Some(ts) = flow.facts.get_ts_facts(target.0) else { return false };
            let Some((scope, name, _)) = ts.callable_bindings.iter().find(|(_, _, id)| *id == target.1)
            else { return false };
            if ts.exported_bindings.iter().any(|binding| binding.local == *name)
                || !ts.value_flow.callable_value_uses.as_ref()
                    .and_then(|uses| uses.get(scope)).is_some_and(|uses| uses.contains(name))
                || ts.value_flow.callbacks.reused_callables.get(scope)
                    .is_some_and(|uses| uses.contains(name))
            {
                return false;
            }
        } else if !matches!(candidate.executor(), FlowValue::Callable { .. }) {
            return false;
        }
    }
    matched
}
