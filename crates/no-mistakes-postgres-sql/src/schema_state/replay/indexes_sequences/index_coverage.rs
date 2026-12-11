use super::{resolve, SchemaState};

pub(super) fn for_create(
    state: &SchemaState,
    owner: &(String, String),
    check_partitions: bool,
) -> (bool, bool) {
    if !check_partitions {
        let indexes_proven = resolve::schema_relations(state, &owner.0)
            .all(|relation| relation.coverage.indexes.is_proven());
        return (indexes_proven, false);
    }
    let cached = state.attachment_coverage.as_ref();
    let find_partitions = cached.is_none();
    let mut has_partitions = cached.is_some_and(|coverage| coverage.has_partitions(owner));
    let mut indexes_proven = true;
    for (key, relation) in &state.relations {
        if find_partitions && relation.partition_of.as_ref() == Some(owner) {
            has_partitions = true;
        }
        indexes_proven &= key.0 != owner.0 || relation.coverage.indexes.is_proven();
        if !indexes_proven && (!find_partitions || has_partitions) {
            break;
        }
    }
    (indexes_proven, has_partitions)
}
