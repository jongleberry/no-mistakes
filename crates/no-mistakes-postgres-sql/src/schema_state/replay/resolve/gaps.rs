use crate::schema_state::{
    OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance, SchemaState,
};

pub(in crate::schema_state::replay) fn mark_index_removal_gap(
    state: &mut SchemaState,
    key: (String, String),
    index: &str,
    reason: &str,
    at: &SchemaProvenance,
) {
    let relation = state.relations.get_mut(&key).expect("resolved index owner");
    relation
        .indexes
        .get_mut(index)
        .expect("resolved index")
        .proven = false;
    relation.coverage.mark_possible_index_removal(reason, at);
    state.sync_relation_namespace(&key);
    record_gap(
        state,
        key,
        &[SchemaCoverageCategory::Indexes],
        reason,
        at,
        false,
    );
}

pub(in crate::schema_state::replay) fn mark_resolved_gap(
    state: &mut SchemaState,
    key: (String, String),
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let relation = state.relations.get_mut(&key).expect("resolved DDL target");
    for category in categories {
        relation.mark_mutation_unknown(*category, reason, provenance);
    }
    if categories.contains(&SchemaCoverageCategory::Indexes) {
        state.sync_relation_namespace(&key);
    }
    record_gap(state, key, categories, reason, provenance, false);
}

pub(in crate::schema_state::replay) fn mark_non_primary_constraint_gap(
    state: &mut SchemaState,
    key: (String, String),
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let relation = state.relations.get_mut(&key).expect("resolved DDL target");
    relation
        .coverage
        .mark_non_primary_constraint_unknown(reason, provenance);
    record_gap(
        state,
        key,
        &[SchemaCoverageCategory::Constraints],
        reason,
        provenance,
        false,
    );
}

pub(in crate::schema_state::replay) fn record_query_catalog_gap(
    state: &mut SchemaState,
    key: (String, String),
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    record_gap(state, key, categories, reason, provenance, true);
}

pub(super) fn record_gap(
    state: &mut SchemaState,
    key: (String, String),
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
    query_catalog_only: bool,
) {
    state.record_opaque_statement(OpaqueSchemaStatement {
        file: provenance.file.clone(),
        line: provenance.line,
        replay_step: provenance.replay_step,
        query_catalog_only,
        preserves_namespace: provenance.preserves_namespace,
        reason: reason.to_string(),
        target: Some(key),
        categories: categories.to_vec(),
        view_kind: None,
    });
}

pub(super) fn unknown_column_rename(
    state: &mut SchemaState,
    table: &super::SqlQualifiedName,
    old: &str,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    at: &SchemaProvenance,
) {
    use crate::idents::stored_identifier;

    // A rename can change a descendant's key, but cannot introduce an edge.
    let roots = state
        .relations
        .keys()
        .filter(|key| stored_identifier(&key.1) == stored_identifier(&table.name))
        .cloned()
        .collect();
    let targets = super::drop_descendant_closure(state, roots, true);
    for key in targets.dropped.into_iter().chain(targets.uncertain) {
        let relation = state
            .relations
            .get_mut(&key)
            .expect("existing rename candidate");
        // Keep a known key when every referenced column is distinct from the rename.
        if relation.partition_key_ast.as_deref().is_some_and(|expr| {
            let columns = crate::idents::collect_column_identities(expr);
            !columns.is_empty()
                && columns
                    .iter()
                    .all(|name| stored_identifier(name) != stored_identifier(old))
        }) {
            continue;
        }
        if relation.partition_key.is_some() {
            relation.mark_possible_detachment(reason, at);
        }
    }
    for relation in state.relations.values_mut() {
        for category in categories {
            if *category != SchemaCoverageCategory::Partitions {
                relation.mark_mutation_unknown(*category, reason, at);
            }
        }
    }
    super::record_unbound(state, categories, reason, at);
}
