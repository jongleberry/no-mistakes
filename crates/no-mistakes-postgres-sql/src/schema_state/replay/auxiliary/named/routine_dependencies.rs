use super::function_keys;
use crate::schema_state::{SchemaFunctionKey, SchemaState, SqlSchemaFunctionRef};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn bind(
    state: &SchemaState,
    calls: &[SqlSchemaFunctionRef],
) -> BTreeSet<SchemaFunctionKey> {
    calls
        .iter()
        .filter_map(|call| {
            call.name.schema.as_ref()?;
            let signature = call.argument_types.as_deref()?;
            let keys = function_keys(state, &call.name, Some(signature));
            keys.into_iter().next()
        })
        .collect()
}

pub(super) fn remove_cascade(
    state: &mut SchemaState,
    root: &SchemaFunctionKey,
) -> BTreeSet<SchemaFunctionKey> {
    let mut callers = BTreeMap::<_, Vec<_>>::new();
    for (key, function) in &state.functions {
        for dependency in &function.function_dependencies {
            callers
                .entry(dependency.clone())
                .or_default()
                .push(key.clone());
        }
    }
    let mut removed = BTreeSet::new();
    let mut pending = vec![root.clone()];
    while let Some(key) = pending.pop() {
        if removed.insert(key.clone()) {
            state.functions.remove(&key);
            if let Some(dependents) = callers.remove(&key) {
                pending.extend(dependents);
            }
        }
    }
    removed
}
