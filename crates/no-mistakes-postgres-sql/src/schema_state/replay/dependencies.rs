use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName,
};

pub(super) mod expressions;
mod possible_relations;
pub(super) use possible_relations::invalidate as invalidate_possible_relation_dependencies;
mod incoming;
mod partitions;
pub(super) use incoming::{incoming_by_target, invalidate_matching_constraints};
pub(super) use partitions::possible_partition_descendants;

pub(super) fn invalidate_referencing_constraints(
    state: &mut SchemaState,
    dropped_owner: Option<(String, String)>,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    match dropped_owner {
        Some((owner_schema, owner_table)) => {
            invalidate_matching_constraints(
                state,
                |schema, table| schema == &owner_schema && table == &owner_table,
                reason,
                provenance,
            );
        }
        None => super::resolve::poison_all_defined(
            state,
            &[SchemaCoverageCategory::Constraints],
            reason,
            provenance,
        ),
    }
}

pub(super) fn remove_owned_sequences(
    state: &mut SchemaState,
    dropped_relations: &std::collections::BTreeSet<(String, String)>,
) -> Vec<(String, String)> {
    state.competing_sequence_indexes.retain(|_, owners| {
        owners.retain(|owner, _| !dropped_relations.contains(owner));
        !owners.is_empty()
    });
    let mut dropped = Vec::new();
    state.retain_replayed_sequences(|key, sequence| {
        let owned = sequence.loses_all_owners(|(schema, table, _)| {
            dropped_relations.contains(&(schema.clone(), table.clone()))
        });
        if owned {
            dropped.push(key.clone());
        }
        !owned
    });
    dropped
}

pub(super) fn invalidate_dropped_relation_expressions(
    state: &mut SchemaState,
    names: impl IntoIterator<Item = (String, String)>,
    at: &SchemaProvenance,
) {
    let names: expressions::DroppedNames = names.into_iter().collect();
    let reason = "DDL cascade may remove expressions referencing a dropped relation";
    let mut index_keys = Vec::new();
    for (key, rel) in &mut state.relations {
        for col in &mut rel.columns {
            if col
                .default_sequence
                .as_ref()
                .is_some_and(|seq| names.contains_qualified(seq))
            {
                col.default_expression = None;
                col.default_ast = None;
                col.default_domain_casts.clear();
                col.default_provenance = None;
                col.default_sequence = None;
            }
        }
        if names.invalidate_relation(rel, reason, at) {
            index_keys.push(key.clone());
        }
    }
    sync_index_namespaces(state, index_keys);
}

pub(in crate::schema_state::replay) fn invalidate_renamed_relation_expressions(
    state: &mut SchemaState,
    name: (String, String),
    at: &SchemaProvenance,
) {
    let names: expressions::DroppedNames = std::iter::once(name).collect();
    let mut index_keys = Vec::new();
    for (key, relation) in &mut state.relations {
        if names.invalidate_relation(
            relation,
            "relation rename may change stored expressions",
            at,
        ) {
            index_keys.push(key.clone());
        }
    }
    sync_index_namespaces(state, index_keys);
}

pub(super) fn invalidate_expression_dependencies(
    state: &mut SchemaState,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    use SchemaCoverageCategory as Cat;
    let mut index_keys = Vec::new();
    for (key, rel) in &mut state.relations {
        if rel
            .columns
            .iter()
            .any(|col| col.default_expression.is_some() || col.generated_expression.is_some())
        {
            rel.coverage.mark_unknown(Cat::Columns, reason, provenance);
        }
        if !rel.check_constraints.is_empty() {
            rel.coverage
                .mark_unknown(Cat::Constraints, reason, provenance);
        }
        if rel.indexes.values().any(|index| {
            index.predicate.is_some() || index.keys.iter().any(|key| key.column.is_none())
        }) {
            rel.mark_unknown(Cat::Indexes, reason, provenance);
            index_keys.push(key.clone());
        }
    }
    sync_index_namespaces(state, index_keys);
}

fn sync_index_namespaces(state: &mut SchemaState, keys: Vec<(String, String)>) {
    for key in keys {
        state.sync_relation_namespace(&key);
    }
}

pub(super) fn invalidate_partition_triggers(
    state: &mut SchemaState,
    root: &(String, String),
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let descendants = super::resolve::drop_descendant_closure(state, vec![root.clone()], false);
    for key in descendants
        .dropped
        .into_iter()
        .skip(1)
        .chain(descendants.uncertain)
    {
        let partition = state.relations.get_mut(&key).expect("known partition");
        partition.coverage.mark_mutation_unknown(
            SchemaCoverageCategory::Triggers,
            reason,
            provenance,
        );
    }
}

pub(super) fn mark_unknown_reference(
    state: &mut crate::schema_state::SchemaState,
    key: &(String, String),
    provenance: &SchemaProvenance,
) {
    for target in super::resolve::descendant_closure(state, key.clone(), false) {
        let relation = state.relations.get_mut(&target).expect("known relation");
        relation.coverage.mark_unknown(
            crate::schema_state::SchemaCoverageCategory::Constraints,
            "foreign key target columns cannot be proven",
            provenance,
        );
    }
}

pub(super) fn reference_columns(
    state: &SchemaState,
    name: &SqlQualifiedName,
    explicit_columns: &[String],
) -> Option<((String, String), Vec<String>)> {
    let key = super::resolve::relation_key(state, name)?;
    if !explicit_columns.is_empty() {
        return Some((key, explicit_columns.to_vec()));
    }
    let relation = &state.relations[&key];
    if !relation.coverage.columns.is_proven() || !relation.coverage.constraints.is_proven() {
        return None;
    }
    let columns = relation.primary_key.as_ref()?.columns.clone();
    Some((key, columns))
}

#[cfg(test)]
mod expressions_tests;
