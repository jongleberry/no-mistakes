use no_mistakes_ts_facts::extract::{
    FiniteIdentifierGuard, GuardKind, GuardSubject, ValueBinding, ValueFlowFacts,
};

pub fn guard_subject_holds(
    flow: &ValueFlowFacts,
    binding: Option<&ValueBinding>,
    name: &str,
    scope: usize,
    guard: &FiniteIdentifierGuard,
) -> bool {
    match guard.subject {
        Some(GuardSubject::Binding {
            scope: guard_scope,
            declared_at,
        }) => match binding {
            Some(binding) => binding.scope == guard_scope && binding.declared_at == declared_at,
            // A local written again has no single binding. Its scope and name
            // identify the declaration.
            None => {
                scope == guard_scope
                    && (flow.identifier_writes.iter().any(|write| {
                        write.scope == scope && write.name == name && write.assigned.is_some()
                    }) || flow
                        .identifiers
                        .overwritten
                        .iter()
                        .any(|local| local.scope == scope && local.name == name))
            }
        },
        Some(GuardSubject::Parameter {
            scope: guard_scope,
            owner,
            index,
        }) => {
            scope == guard_scope
                && binding.is_none()
                && flow.parameters.iter().any(|parameter| {
                    parameter.owner == owner
                        && parameter.index == index
                        && parameter.scope == guard_scope
                        && parameter.name == name
                })
        }
        None => false,
    }
}

pub fn written_since(flow: &ValueFlowFacts, guard: &FiniteIdentifierGuard, use_at: u32) -> bool {
    let from = match guard.kind {
        GuardKind::Assertion { call, .. } => call,
        _ => guard.from,
    };
    let scope = match guard.subject {
        Some(GuardSubject::Binding { scope, .. } | GuardSubject::Parameter { scope, .. }) => scope,
        None => return false,
    };
    if (!guard.members.is_empty() || matches!(guard.kind, GuardKind::Lookup))
        && flow
            .registry_mutations
            .iter()
            .any(|mutation| mutation.scope == scope && mutation.name == guard.name)
    {
        return true;
    }
    // A loop that starts after the proof runs its later writes before its next
    // use, without checking again.
    let repeats = |at: u32| {
        flow.identifiers.loops.iter().any(|&(start, end)| {
            start >= from && (start..end).contains(&use_at) && (start..end).contains(&at)
        })
    };
    flow.identifier_writes.iter().any(|write| {
        write.scope == scope
            && write.name == guard.name
            && write.at > from
            && (write.at < use_at || repeats(write.at))
            && write
                .members
                .iter()
                .zip(&guard.members)
                .all(|(written, guarded)| written.as_ref().is_none_or(|written| written == guarded))
    })
}
