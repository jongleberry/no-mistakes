use super::{resolve, SchemaRelation, SchemaState};

pub(super) fn index_backed_name(
    state: &SchemaState,
    views: &std::collections::BTreeSet<(String, String)>,
    key: &(String, String),
    columns: Option<&str>,
    label: &str,
) -> String {
    super::super::names::allocate_generated_name(&key.1, columns, label, |candidate| {
        resolve::schema_name_taken(state, Some(views), &key.0, candidate)
            || state
                .relations
                .get(key)
                .is_some_and(|rel| constraint_name_taken(rel, candidate))
    })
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
