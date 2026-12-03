use super::{named, uncertain};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaFunctionRef};

pub(super) fn apply(
    state: &mut SchemaState,
    target: &SqlSchemaFunctionRef,
    new: &SqlQualifiedName,
    conditional: bool,
    known_path: bool,
    at: &SchemaProvenance,
) {
    let keys = uncertain::routine_targets(state, target, false, known_path);
    let exact = known_path
        && !conditional
        && matches!(keys.as_slice(), [key] if state.functions[key].has_proven_identity());
    if keys.is_empty() {
        named::invalidate_untracked_function(state, &target.name, at);
        return;
    }
    named::invalidate_functions(state, keys.clone(), at);
    for key in keys {
        let mut destination = key.clone();
        destination.name.clone_from(&new.name);
        if let Some(schema) = &new.schema {
            destination.schema.clone_from(schema);
        }
        if state.functions.contains_key(&destination) {
            continue;
        }
        let function = if exact {
            state.functions.remove(&key).expect("resolved routine")
        } else {
            state.functions[&key].clone()
        };
        state.functions.insert(destination, function);
    }
}
