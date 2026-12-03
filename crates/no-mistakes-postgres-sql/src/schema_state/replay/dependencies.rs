use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName,
};

pub(super) fn invalidate_referencing_constraints(
    state: &mut SchemaState,
    dropped_owner: Option<(String, String)>,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    match dropped_owner {
        Some((owner_schema, owner_table)) => {
            let affected: Vec<_> = state
                .relations
                .iter()
                .filter(|(_, rel)| {
                    rel.foreign_keys.values().any(|fk| {
                        fk.referenced_schema == owner_schema && fk.referenced_table == owner_table
                    })
                })
                .map(|((s, t), _)| SqlQualifiedName {
                    schema: Some(s.clone()),
                    name: t.clone(),
                })
                .collect();
            for target in affected {
                super::resolve::apply_opaque(
                    state,
                    Some(&target),
                    &[SchemaCoverageCategory::Constraints],
                    reason,
                    provenance,
                );
            }
        }
        None => super::resolve::poison_all_defined(
            state,
            &[SchemaCoverageCategory::Constraints],
            reason,
            provenance,
        ),
    }
}
