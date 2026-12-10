use super::super::possible_tables;
use super::{
    effective_search_path, relation_key, schema_name_taken, SchemaState, SqlQualifiedName,
};

pub(in crate::schema_state::replay) fn regclass_relation_key(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> Option<(String, String)> {
    if name.schema.is_some() {
        return relation_key(state, name)
            .filter(|key| !state.possibly_removed_tables.contains(key));
    }
    let schema = effective_search_path(state).into_iter().find(|schema| {
        possible_tables::may_have_untracked_binding(state, schema, &name.name)
            || schema_name_taken(state, schema, &name.name)
            || state
                .possible_tables
                .contains_key(&(schema.clone(), name.name.clone()))
    })?;
    let key = (schema, name.name.clone());
    (state.relations.contains_key(&key)
        && !state.possibly_removed_tables.contains(&key)
        && !possible_tables::may_have_untracked_binding(state, &key.0, &name.name))
    .then_some(key)
}
