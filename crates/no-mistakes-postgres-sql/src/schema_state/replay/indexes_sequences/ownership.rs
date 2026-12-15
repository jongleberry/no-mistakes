use super::{resolve, SchemaProvenance, SchemaState, SqlQualifiedName};
use crate::schema_state::SqlSchemaEventKind as Kind;

pub(in crate::schema_state::replay) fn apply(
    state: &mut SchemaState,
    kind: &Kind,
    provenance: &SchemaProvenance,
) {
    match kind {
        Kind::AlterSequenceOwner { name, owner, .. } => alter_owner(state, name, owner.as_deref()),
        Kind::DropSequence {
            name,
            if_exists,
            cascade,
        } => drop_sequence(state, name, *if_exists, *cascade, provenance),
        _ => unreachable!("sequence ownership and drop events only"),
    }
}

pub(super) fn resolve_owner(
    state: &SchemaState,
    parts: &[String],
) -> Option<(String, String, String)> {
    match parts {
        [table, column] => {
            let (schema, table) = resolve::relation_key(
                state,
                &SqlQualifiedName {
                    schema: None,
                    name: table.clone(),
                },
            )?;
            Some((schema, table, column.clone()))
        }
        [.., schema, table, column] => Some((schema.clone(), table.clone(), column.clone())),
        _ => None,
    }
}

pub(in crate::schema_state::replay) fn sequence_key(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> Option<(String, String)> {
    if let Some(schema) = &name.schema {
        let key = (schema.clone(), name.name.clone());
        return state.sequences.contains_key(&key).then_some(key);
    }
    resolve::effective_search_path(state)
        .into_iter()
        .map(|schema| (schema, name.name.clone()))
        .find(|key| state.sequences.contains_key(key))
}

fn alter_owner(state: &mut SchemaState, name: &SqlQualifiedName, owner: Option<&[String]>) {
    let Some(key) = sequence_key(state, name) else {
        return;
    };
    let owner = owner.and_then(|parts| resolve_owner(state, parts));
    if let Some(sequence) = state.sequences.get_mut(&key) {
        sequence.owned_by = owner;
    }
}

pub(in crate::schema_state::replay) fn drop_sequence(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    // The first possible sequence is gone on either branch. If it existed,
    // a later search-path candidate may still be present.
    let key = match &name.schema {
        Some(schema) => Some((schema.clone(), name.name.clone())),
        None => resolve::effective_search_path(state)
            .into_iter()
            .map(|schema| (schema, name.name.clone()))
            .find(|key| {
                state.sequences.contains_key(key) || state.uncertain_sequence_names.contains(key)
            }),
    };
    let removed = key.and_then(|key| state.remove_replayed_sequence(&key));
    if cascade && (removed.is_some() || !if_exists || state.has_relation_opacity()) {
        super::super::dependencies::invalidate_expression_dependencies(
            state,
            "DROP SEQUENCE CASCADE may remove dependent expressions",
            provenance,
        );
    }
}
