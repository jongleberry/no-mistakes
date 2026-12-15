use super::{SchemaCoverageCategory, SchemaProvenance, SchemaState};

pub(in crate::schema_state::replay) fn invalidate_matching_constraints(
    state: &mut SchemaState,
    matches: impl Fn(&String, &String) -> bool,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let affected: Vec<_> = state
        .relations
        .iter()
        .filter(|(_, rel)| {
            rel.foreign_keys
                .values()
                .any(|fk| matches(&fk.referenced_schema, &fk.referenced_table))
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in affected {
        super::super::resolve::mark_resolved_gap(
            state,
            key,
            &[SchemaCoverageCategory::Constraints],
            reason,
            provenance,
        );
    }
}
