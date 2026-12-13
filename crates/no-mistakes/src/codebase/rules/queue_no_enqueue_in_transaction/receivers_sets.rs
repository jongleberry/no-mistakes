use super::FileEnv;
use crate::codebase::dependencies::extract::{
    CallableId, ValueExpression, ValueFlowFacts, ValueParameter, ValueType,
};
use crate::fx::FxHashSet;

pub(in super::super) fn array_returns(flow: &ValueFlowFacts) -> FxHashSet<CallableId> {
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

pub(in super::super) fn structural_params(
    parameters: &[ValueParameter],
) -> FxHashSet<(usize, &str)> {
    parameters
        .iter()
        .filter(|parameter| matches!(parameter.type_reference, Some(ValueType::Object(_))))
        .map(|parameter| (parameter.scope, parameter.name.as_str()))
        .collect()
}

/// Bindings whose initializer must not be trusted inside a transaction callback.
pub(in super::super) fn invalidated_locals<'a>(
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

pub(in super::super) fn written_members(
    flow: &ValueFlowFacts,
) -> FxHashSet<(usize, &str, Option<&str>)> {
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

impl FileEnv<'_> {
    pub(in super::super) fn local_callable(&self, scope: usize, name: &str) -> Option<CallableId> {
        self.local_callables.get(&(scope, name)).copied()
    }

    pub(in super::super) fn is_promise_settler_param(
        &self,
        owner: Option<CallableId>,
        expr: &ValueExpression,
    ) -> bool {
        let Some(owner) = owner else {
            return false;
        };
        matches!(expr, ValueExpression::Named { name, scope: Some(scope), .. }
            if self.promise_settler_params.contains(&(owner, *scope, name.as_str())))
    }
}

pub(in super::super) fn nested_member_writes(
    flow: &ValueFlowFacts,
) -> FxHashSet<(usize, &str, Option<&str>)> {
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

impl FileEnv<'_> {
    pub(in super::super) fn has_member_write(
        &self,
        scope: usize,
        name: &str,
        member: &str,
    ) -> bool {
        self.written_members.contains(&(scope, name, Some(member)))
            || self.written_members.contains(&(scope, name, None))
    }
}

// A single bare reference must be the use being checked. Passing a value
// elsewhere, writing a property or sharing it with another alias spends an
// additional reference and prevents this proof.
pub(in super::super) fn single_uses<'a>(
    file: &'a super::TsFileFacts,
    arrays: &FxHashSet<CallableId>,
) -> FxHashSet<(usize, &'a str)> {
    if arrays.is_empty() {
        return FxHashSet::default();
    }
    let mut seen = FxHashSet::default();
    let mut shared = FxHashSet::default();
    for reference in &file.symbol_references {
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
