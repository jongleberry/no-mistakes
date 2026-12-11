use crate::schema_state::{
    OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance, SchemaState,
};

pub(in crate::schema_state::replay) fn mark_resolved_gap(
    state: &mut SchemaState,
    key: (String, String),
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let relation = state.relations.get_mut(&key).expect("resolved DDL target");
    for category in categories {
        relation.mark_unknown(*category, reason, provenance);
    }
    record_resolved_gap(state, key, categories, reason, provenance);
}

pub(in crate::schema_state::replay) fn record_resolved_gap(
    state: &mut SchemaState,
    key: (String, String),
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    state.opaque_statements.push(OpaqueSchemaStatement {
        file: provenance.file.clone(),
        line: provenance.line,
        replay_step: provenance.replay_step,
        preserves_namespace: provenance.preserves_namespace,
        reason: reason.to_string(),
        target: Some(key),
        categories: categories.to_vec(),
    });
}
