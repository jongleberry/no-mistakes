use super::{resolve, SchemaRelation, SchemaState};
use std::collections::BTreeSet;

pub(super) fn index_backed_name(
    state: &SchemaState,
    key: &(String, String),
    columns: Option<&str>,
    label: &str,
) -> String {
    super::super::names::allocate_generated_name(&key.1, columns, label, |candidate| {
        index_backed_name_taken(state, key, candidate)
    })
}

pub(super) fn generated_primary_key_candidates(
    state: &SchemaState,
    key: &(String, String),
) -> Option<BTreeSet<String>> {
    use super::super::names;

    if !names::primary_key_namespace_is_bounded(state, &key.0) {
        return None;
    }
    let mut candidates = BTreeSet::new();
    names::allocate_generated_name(&key.1, None, "pkey", |candidate| {
        if index_backed_name_taken(state, key, candidate) {
            return true;
        }
        candidates.insert(candidate.to_owned());
        state.possibly_moved_relation_name(&key.0, candidate)
    });
    Some(candidates)
}

fn index_backed_name_taken(state: &SchemaState, key: &(String, String), candidate: &str) -> bool {
    resolve::schema_name_taken(state, &key.0, candidate)
        || state
            .relations
            .get(key)
            .is_some_and(|rel| constraint_name_taken(rel, candidate))
}

pub(in crate::schema_state::replay) fn constraint_name_taken(
    rel: &SchemaRelation,
    candidate: &str,
) -> bool {
    rel.check_constraints.contains_key(candidate)
        || rel.unique_constraints.contains_key(candidate)
        || rel.foreign_keys.contains_key(candidate)
        || rel
            .primary_key
            .as_ref()
            .is_some_and(|pk| pk.name == candidate)
}
