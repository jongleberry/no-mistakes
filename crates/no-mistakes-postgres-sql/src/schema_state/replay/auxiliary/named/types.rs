use super::{enum_key, resolve};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
};

pub(super) fn drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    at: &SchemaProvenance,
) {
    let Some(key) = enum_key(state, name) else {
        if cascade && (!if_exists || !state.opaque_statements.is_empty()) {
            resolve::poison_all_defined(
                state,
                &Cat::ALL,
                "DROP TYPE CASCADE on an unknown type",
                at,
            );
        }
        return;
    };
    state.enums.remove(&key);
    if !cascade {
        return;
    }
    let columns: Vec<_> = state
        .relations
        .iter()
        .flat_map(|(relation, rel)| {
            rel.columns
                .iter()
                .filter(|col| col.enum_type.as_ref() == Some(&key))
                .map(|col| (relation.clone(), col.name.clone()))
        })
        .collect();
    for (relation, column) in columns {
        drop_enum_column(state, &relation, &column, at);
    }
    let routines: Vec<_> = state
        .functions
        .iter()
        .filter(|(_, function)| function.type_dependencies.contains(&key))
        .map(|(key, _)| key.clone())
        .collect();
    for function in routines {
        state.functions.remove(&function);
        super::cascade_function(state, &function, at);
    }
    super::expression_dependents::drop_enum(state, &key, at);
    let views: Vec<_> = state
        .relations
        .iter()
        .filter(|(_, relation)| {
            relation
                .view
                .as_ref()
                .is_some_and(|view| view.type_dependencies.contains(&key))
        })
        .map(|(key, _)| key.clone())
        .collect();
    if !views.is_empty() {
        super::views::cascade_relation_dependents(state, &views, at);
    }
}

fn drop_enum_column(
    state: &mut SchemaState,
    relation: &(String, String),
    column: &str,
    at: &SchemaProvenance,
) {
    super::super::super::alter::drop_column_cascade(state, relation, column, at);
}
