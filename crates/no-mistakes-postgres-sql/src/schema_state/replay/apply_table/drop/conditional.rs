use super::resolve;
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName,
};

pub(in crate::schema_state::replay) fn record_conditional_drop(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    temporary_may_be_absent: bool,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let candidates = super::super::super::possible_tables::bindings_with_temporary_presence(
        state,
        table,
        temporary_may_be_absent,
    );
    if candidates.is_empty() {
        resolve::apply_scoped_opaque(state, table, categories, reason, provenance);
    }
    for (schema, name) in candidates {
        let key = (schema.clone(), name.clone());
        if state.relations.get(&key).is_some_and(|relation| {
            matches!(
                relation.kind,
                SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable
            )
        }) {
            state.possibly_removed_tables.insert(key);
        }
        let target = SqlQualifiedName {
            schema: Some(schema),
            name,
        };
        resolve::apply_scoped_opaque(state, &target, categories, reason, provenance);
    }
}

/// Drop only statements tied to the removed identities. Other targets retain their gaps.
pub(super) fn retire_gaps(state: &mut SchemaState, dropped: &[(String, String)]) {
    if !state.opaque_statements.is_empty() {
        let retired: std::collections::BTreeSet<_> = dropped.iter().collect();
        state.retain_opaque_statements(|gap| {
            gap.target
                .as_ref()
                .is_none_or(|target| !retired.contains(target))
        });
    }
}
