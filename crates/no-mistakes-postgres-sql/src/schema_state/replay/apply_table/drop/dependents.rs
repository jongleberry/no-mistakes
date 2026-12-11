use super::{auxiliary, dependencies, SchemaProvenance, SchemaState};

pub(super) fn invalidate_possible_dependents(
    state: &mut SchemaState,
    targets: &[(String, String)],
    cascade: bool,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    for target in targets {
        dependencies::invalidate_referencing_constraints(
            state,
            Some(target.clone()),
            reason,
            provenance,
        );
    }
    if cascade {
        auxiliary::invalidate_possible_removals(state, targets, true, reason, provenance);
    }
}
