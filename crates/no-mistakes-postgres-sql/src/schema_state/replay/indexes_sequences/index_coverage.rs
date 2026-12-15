use super::SchemaState;

pub(super) fn for_create(
    state: &SchemaState,
    owner: &(String, String),
    check_partitions: bool,
) -> (bool, bool) {
    let indexes_proven = !state.schema_has_uncertain_index_coverage(&owner.0);
    if !check_partitions {
        return (indexes_proven, false);
    }
    let has_partitions = state.attachment_coverage.as_ref().map_or_else(
        || state.has_partition_children(owner),
        |c| c.has_partitions(owner),
    );
    (indexes_proven, has_partitions)
}
