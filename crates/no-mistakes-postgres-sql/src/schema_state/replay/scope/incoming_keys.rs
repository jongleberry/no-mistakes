use crate::schema_state::{SchemaProvenance, SchemaState};

pub(in crate::schema_state::replay) fn invalidate_incoming_keys(
    state: &mut SchemaState,
    targets: Vec<(String, String)>,
    include_partitions: bool,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    use super::super::dependencies;
    if targets.is_empty() {
        dependencies::invalidate_referencing_constraints(state, None, reason, provenance);
        return;
    }
    let targets = if include_partitions {
        dependencies::possible_partition_descendants(state, targets)
    } else {
        targets.into_iter().collect()
    };
    for target in targets {
        dependencies::invalidate_referencing_constraints(state, Some(target), reason, provenance);
    }
}
