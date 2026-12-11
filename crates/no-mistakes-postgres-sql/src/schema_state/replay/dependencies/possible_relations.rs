use super::{expressions::DroppedNames, SchemaCoverageCategory, SchemaProvenance, SchemaState};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay) fn invalidate(
    state: &mut SchemaState,
    possible: &BTreeSet<(String, String)>,
    provenance: &SchemaProvenance,
) {
    if possible.is_empty() {
        return;
    }
    let names: DroppedNames = possible.iter().cloned().collect();
    let reason = "DDL cascade may remove dependencies on the prior relation";
    for relation in state.relations.values_mut() {
        names.invalidate_relation(relation, reason, provenance);
        if relation.triggers.values().any(|trigger| {
            trigger
                .referenced_table
                .as_ref()
                .is_some_and(|key| names.contains_qualified(key))
        }) {
            relation.mark_unknown(SchemaCoverageCategory::Triggers, reason, provenance);
        }
    }
}
