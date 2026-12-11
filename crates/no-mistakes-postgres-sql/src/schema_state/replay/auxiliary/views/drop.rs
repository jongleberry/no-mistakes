use super::{cascade_relation_dependents, resolve, view_kind, Cat};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};

pub(in crate::schema_state::replay) fn drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    materialized: bool,
    if_exists: bool,
    cascade: bool,
    at: &SchemaProvenance,
) {
    let kind = view_kind(materialized);
    let key = resolve::relation_key(state, name).filter(|key| state.relations[key].kind == kind);
    if let Some(key) = key {
        state.relations.remove(&key);
        if cascade {
            cascade_relation_dependents(state, &[key], at);
        }
    } else if cascade && (!if_exists || state.has_relation_opacity()) {
        resolve::poison_all_defined(
            state,
            &[Cat::Columns, Cat::Indexes, Cat::Triggers],
            "DROP VIEW CASCADE on an unknown target",
            at,
        );
        for view in state
            .relations
            .values_mut()
            .filter_map(|rel| rel.view.as_mut())
        {
            view.dependencies_complete = false;
        }
    }
}
