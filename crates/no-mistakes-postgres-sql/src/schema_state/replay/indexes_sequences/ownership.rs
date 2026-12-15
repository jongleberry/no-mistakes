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
        sequence.possible_owners.clear();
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
    let candidates = drop_candidates(state, name);
    let mut removed = false;
    for (position, key) in candidates.into_iter().enumerate() {
        if position == 0 {
            state.remove_replayed_sequence(&key);
        } else if let Some(sequence) = state.sequences.get_mut(&key) {
            sequence.name_uncertain = true;
            state.uncertain_sequence_names.insert(key);
        }
        removed = true;
    }
    if cascade && (removed || !if_exists || state.has_relation_opacity()) {
        super::super::dependencies::invalidate_expression_dependencies(
            state,
            "DROP SEQUENCE CASCADE may remove dependent expressions",
            provenance,
        );
    }
}

// The first candidate is absent after either branch. Later ones can be
// removed only if all earlier candidates were absent.
fn drop_candidates(state: &SchemaState, name: &SqlQualifiedName) -> Vec<(String, String)> {
    let path = name.schema.as_ref().map_or_else(
        || resolve::effective_search_path(state),
        |schema| vec![schema.clone()],
    );
    let mut candidates = Vec::new();
    for schema in path {
        let key = (schema, name.name.clone());
        if state.uncertain_sequence_names.contains(&key) {
            candidates.push(key);
        } else if state.sequences.contains_key(&key) {
            candidates.push(key);
            break;
        }
    }
    candidates
}

// The retained and newly created sequences agree on presence, but the
// previous comment and ownership need not survive a possible drop.
pub(super) fn merge_guarded_creation(
    state: &mut SchemaState,
    key: (String, String),
    owner: Option<(String, String, String)>,
) {
    if state.competing_sequence_indexes.contains_key(&key) {
        return;
    }
    let Some(sequence) = state.sequences.get_mut(&key) else {
        return;
    };
    if sequence.name_uncertain {
        sequence.name_uncertain = false;
        state.uncertain_sequence_names.remove(&key);
        sequence.comment = None;
        sequence.comment_provenance = None;
        if sequence.possible_owners.is_empty() && sequence.owned_by != owner {
            sequence.possible_owners.push(sequence.owned_by.take());
        }
        if !sequence.possible_owners.is_empty() && !sequence.possible_owners.contains(&owner) {
            sequence.possible_owners.push(owner);
        }
    }
}

pub(super) fn occupied(state: &SchemaState, schema: &str, name: &str) -> bool {
    resolve::schema_name_taken(state, schema, name)
        || state
            .competing_sequence_indexes
            .contains_key(&(schema.to_owned(), name.to_owned()))
}
