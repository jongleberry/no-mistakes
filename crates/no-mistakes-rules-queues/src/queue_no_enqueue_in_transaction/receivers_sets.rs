use super::host::TransactionFileFacts;
use no_mistakes_ts_facts::extract::{
    CallableId, ValueCall, ValueExpression, ValueFlowFacts, ValueParameter, ValueType,
};
use no_mistakes_ts_facts::fx::FxHashSet;

// A single bare reference must be the use being checked. Passing a value
// elsewhere, writing a property or sharing it with another alias spends an
// additional reference and prevents this proof.
pub(super) fn single_uses<'a>(
    file: TransactionFileFacts<'a>,
    arrays: &FxHashSet<CallableId>,
) -> FxHashSet<(usize, &'a str)> {
    if arrays.is_empty() {
        return FxHashSet::default();
    }
    let mut seen = FxHashSet::default();
    let mut shared = FxHashSet::default();
    for reference in file.symbol_references {
        if let Some(scope) = reference.callee_binding_scope {
            let key = (scope, reference.callee.as_str());
            if !seen.insert(key) {
                shared.insert(key);
            }
        }
    }
    seen.retain(|key| !shared.contains(key));
    seen
}

pub(super) fn is_callback_param_handle(
    call: Option<&ValueCall>,
    tx_owner: CallableId,
    params: &FxHashSet<(CallableId, usize, &str)>,
) -> bool {
    let Some(call) = call else {
        return false;
    };
    let receiver = match &call.callee {
        ValueExpression::Named { .. } => &call.callee,
        ValueExpression::Member(inner, _) => inner.as_ref(),
        _ => return false,
    };
    matches!(
        receiver,
        ValueExpression::Named { name, scope: Some(scope), .. }
            if params.contains(&(tx_owner, *scope, name.as_str()))
    )
}

pub(super) fn is_param_expr(
    receiver: &ValueExpression,
    tx_owner: CallableId,
    params: &FxHashSet<(CallableId, usize, &str)>,
) -> bool {
    let receiver = match receiver {
        ValueExpression::Member(inner, _) => inner.as_ref(),
        other => other,
    };
    matches!(
        receiver,
        ValueExpression::Named { name, scope: Some(scope), .. }
            if params.contains(&(tx_owner, *scope, name.as_str()))
    )
}

pub fn array_returns(flow: &ValueFlowFacts) -> FxHashSet<CallableId> {
    let mut arrays = FxHashSet::default();
    let mut other = FxHashSet::default();
    for (index, (id, value)) in flow.returns.iter().enumerate() {
        if matches!(value, ValueExpression::Array(_))
            || flow.callbacks.spread_array_returns.contains(&index)
        {
            arrays.insert(*id);
        } else {
            other.insert(*id);
        }
    }
    arrays.retain(|id| !other.contains(id));
    arrays
}

pub fn structural_params(parameters: &[ValueParameter]) -> FxHashSet<(usize, &str)> {
    parameters
        .iter()
        .filter(|parameter| matches!(parameter.type_reference, Some(ValueType::Object(_))))
        .map(|parameter| (parameter.scope, parameter.name.as_str()))
        .collect()
}

/// Bindings whose initializer must not be trusted inside a transaction callback.
pub fn invalidated_locals<'a>(
    flow: &'a ValueFlowFacts,
    declared: &'a [(usize, String, u32)],
) -> FxHashSet<(usize, &'a str)> {
    let mut names: FxHashSet<(usize, &'a str)> = flow
        .bindings
        .iter()
        .filter(|binding| binding.invalidated_at.is_some())
        .map(|binding| (binding.scope, binding.name.as_str()))
        .collect();
    let callable_bindings: FxHashSet<(usize, &str)> = declared
        .iter()
        .map(|(scope, name, _)| (*scope, name.as_str()))
        .collect();
    for write in &flow.identifier_writes {
        let key = (write.scope, write.name.as_str());
        if write.members.is_empty()
            && (callable_bindings.contains(&key)
                || flow
                    .callbacks
                    .bindings
                    .get(&write.scope)
                    .is_some_and(|bindings| bindings.contains_key(write.name.as_str())))
        {
            names.insert(key);
        }
    }
    names
}

pub fn written_members(flow: &ValueFlowFacts) -> FxHashSet<(usize, &str, Option<&str>)> {
    flow.identifier_writes
        .iter()
        .filter(|write| write.members.len() == 1)
        .map(|write| {
            (
                write.scope,
                write.name.as_str(),
                write.members[0].as_deref(),
            )
        })
        .collect()
}

pub fn nested_member_writes(flow: &ValueFlowFacts) -> FxHashSet<(usize, &str, Option<&str>)> {
    flow.identifier_writes
        .iter()
        .filter(|write| write.members.len() > 1)
        .map(|write| {
            (
                write.scope,
                write.name.as_str(),
                write.members[0].as_deref(),
            )
        })
        .collect()
}
