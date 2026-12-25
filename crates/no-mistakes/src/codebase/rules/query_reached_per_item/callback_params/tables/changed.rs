//! Writes that can put another function on an object.
use super::super::is_reassigned_local;
use super::super::resolve_member::has_receiver_mutation;
use super::super::value_proof::has_builtin_mutator_call;
use super::judge::Origin;
use super::TableScope;
use crate::codebase::ts_source::facts::TsFileFacts;

/// Some code writes to the binding or to a member of its value.
pub(super) fn is_changed(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: usize,
) -> bool {
    let exported = &scope.index.mutated_exports.changed;
    (binding == 0 && exported.contains(&(origin.file.to_path_buf(), name.to_string())))
        || is_reassigned_local(origin.ts, name, binding)
        || has_receiver_mutation(origin.ts, name, Some(binding))
}

/// Some code gives the object of a package another member, as `app.item = run`
/// does. `app.locals.title = "x"` changes no function that `app[key]` can pick.
pub(super) fn is_extended(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: usize,
) -> bool {
    let exported = &scope.index.mutated_exports.extended;
    (binding == 0 && exported.contains(&(origin.file.to_path_buf(), name.to_string())))
        || extends_object(origin.ts, name, binding)
}

pub(in super::super) fn extends_object(ts: &TsFileFacts, name: &str, binding: usize) -> bool {
    let flow = &ts.value_flow;
    [&flow.receiver_mutations, &flow.possible_receiver_mutations]
        .into_iter()
        .flatten()
        .filter_map(|objects| objects.get(&binding)?.get(name))
        .filter_map(|history| history.assigned.as_deref())
        .any(|own| own.dynamic.is_some() || own.members.keys().any(|key| !holds_data(ts, key)))
        || has_builtin_mutator_call(ts, name, binding)
}

/// Every write to a member of this name in the file writes plain data.
fn holds_data(ts: &TsFileFacts, key: &str) -> bool {
    let mut writes = ts
        .value_flow
        .identifier_writes
        .iter()
        .filter(|write| {
            write
                .members
                .last()
                .is_some_and(|last| last.as_deref() == Some(key))
        })
        .peekable();
    writes.peek().is_some() && writes.all(|write| ts.table_calls.data_writes.contains(&write.at))
}
