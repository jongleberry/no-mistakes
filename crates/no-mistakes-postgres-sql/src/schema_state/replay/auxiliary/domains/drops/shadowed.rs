use super::{
    invalidate_candidates, mark_uncertain_domains, named, BTreeSet, DomainKey, SchemaProvenance,
    SchemaState,
};

pub(in crate::schema_state::replay::auxiliary) fn shadowed_type(
    state: &mut SchemaState,
    key: DomainKey,
    event: &crate::schema_state::SqlSchemaAuxiliaryEvent,
    cascade: bool,
    at: &SchemaProvenance,
) {
    super::super::super::uncertain::invalidate_named_mutation(state, event, true, at);
    let roots = BTreeSet::from([key]);
    if cascade {
        invalidate_candidates(state, &roots, at, &mut named::CascadeVisited::default());
    } else {
        mark_uncertain_domains(state, roots);
    }
}
