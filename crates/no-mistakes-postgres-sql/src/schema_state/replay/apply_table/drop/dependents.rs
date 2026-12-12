use super::{auxiliary, dependencies, BTreeSet, SchemaProvenance, SchemaState};

pub(super) fn cascade_proven_dependents<'a>(
    state: &mut SchemaState,
    tables: impl Iterator<Item = &'a (String, String)>,
    other_roots: impl Iterator<Item = (String, String)>,
    at: &SchemaProvenance,
    proven_roots: bool,
) {
    let row_types: BTreeSet<_> = tables.cloned().collect();
    let roots = row_types
        .iter()
        .cloned()
        .chain(other_roots)
        .collect::<Vec<_>>();
    auxiliary::cascade_relation_dependents(state, &roots, at, proven_roots);
    auxiliary::cascade_relation_bases(state, &row_types, at);
}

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
