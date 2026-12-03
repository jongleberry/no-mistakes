use super::{resolve, RelationKey};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
};

mod foreign_keys;
mod index_attach;
mod indexes;
pub(in crate::schema_state::replay) use foreign_keys::{
    copy_foreign_keys, invalidate_partition_foreign_keys, propagate_foreign_key,
    validate_foreign_key,
};
pub(in crate::schema_state::replay) use index_attach::{attach_index, finish_index_coverage};
pub(in crate::schema_state::replay) use indexes::{
    copy_indexes, propagate_index, OccupiedIndexNames,
};

pub(super) fn mark_unresolved_attachment(
    state: &mut SchemaState,
    mutation: &super::Mutation,
    provenance: &SchemaProvenance,
) {
    let super::Mutation::AttachPartition { partition, .. } = mutation else {
        return;
    };
    if let Some(child) = resolve::relation_key(state, partition) {
        let categories = mutation.affected_categories();
        let reason = "ATTACH PARTITION parent cannot be resolved statically";
        resolve::apply_opaque(state, Some(partition), &categories, reason, provenance);
        for descendant in resolve::descendant_closure(state, child, false)
            .into_iter()
            .skip(1)
        {
            let relation = state
                .relations
                .get_mut(&descendant)
                .expect("known partition");
            for category in &categories {
                relation
                    .coverage
                    .mark_unknown(*category, reason, provenance);
            }
        }
    }
}

pub(super) fn attach(
    state: &mut SchemaState,
    parent: RelationKey,
    name: &SqlQualifiedName,
    default: bool,
    provenance: &SchemaProvenance,
) {
    let Some(child) = resolve::relation_key(state, name) else {
        if let Some(relation) = state.relations.get_mut(&parent) {
            relation.coverage.mark_unknown(
                Cat::Partitions,
                "partition target cannot be resolved",
                provenance,
            );
        }
        resolve::apply_opaque(
            state,
            Some(name),
            &[
                Cat::Partitions,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Triggers,
            ],
            "ATTACH PARTITION target cannot be resolved statically",
            provenance,
        );
        return;
    };
    let parent_identities: std::collections::BTreeMap<_, _> = state.relations[&parent]
        .columns
        .iter()
        .filter_map(|column| column.identity.map(|kind| (column.name.clone(), kind)))
        .collect();
    if let Some(relation) = state.relations.get_mut(&child) {
        relation.partition_of = Some(parent.clone());
        relation.partition_default = default;
        for column in &mut relation.columns {
            if let Some(kind) = parent_identities.get(&column.name) {
                column.identity = Some(*kind);
            }
        }
    }
    indexes::attach_indexes(state, &parent, &child, provenance);
    inherit_partition_facts(state, &parent, &child, provenance);
    for descendant in resolve::descendant_closure(state, child, false)
        .into_iter()
        .skip(1)
    {
        if let Some(parent) = state.relations[&descendant].partition_of.clone() {
            inherit_partition_facts(state, &parent, &descendant, provenance);
        }
    }
}

fn inherit_partition_facts(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    provenance: &SchemaProvenance,
) {
    copy_foreign_keys(state, parent, child, provenance);
    super::super::auxiliary::clone_partition_triggers(state, parent, child);
    let parent_coverage = state.relations[parent].coverage.clone();
    let parent_checks: Vec<_> = state.relations[parent]
        .check_constraints
        .keys()
        .cloned()
        .collect();
    if let Some(relation) = state.relations.get_mut(child) {
        for column in &mut relation.columns {
            column.local = false;
            column.local_not_null = false;
            column.inheritance_count = 1;
        }
        for check in relation.check_constraints.values_mut() {
            if parent_checks.contains(&check.name) {
                check.local = false;
                check.inheritance_count = 1;
            }
        }
        for category in [Cat::Columns, Cat::Constraints, Cat::Indexes, Cat::Triggers] {
            if !parent_coverage.category(category).is_proven() {
                relation.coverage.mark_unknown(
                    category,
                    "attached parent facts are unproven",
                    provenance,
                );
            }
        }
    }
}

pub(super) fn detach(
    state: &mut SchemaState,
    parent: RelationKey,
    name: &SqlQualifiedName,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, name) else {
        resolve::apply_opaque(
            state,
            Some(name),
            &[
                Cat::Partitions,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Triggers,
            ],
            "DETACH PARTITION target cannot be resolved statically",
            provenance,
        );
        return;
    };
    let relation = state
        .relations
        .get_mut(&key)
        .expect("existing mutation target");
    if relation.partition_of.as_ref() != Some(&parent) {
        return;
    }
    relation.partition_of = None;
    relation.partition_default = false;
    for column in &mut relation.columns {
        column.local = true;
        column.local_not_null = !column.nullable;
        column.inheritance_count = 0;
    }
    for check in relation.check_constraints.values_mut() {
        check.local = true;
        check.inheritance_count = 0;
    }
    for index in relation.indexes.values_mut() {
        index.partition_of = None;
    }
    for fk in relation.foreign_keys.values_mut() {
        fk.partition_of = None;
    }
    for descendant in resolve::descendant_closure(state, key.clone(), false) {
        if let Some(relation) = state.relations.get_mut(&descendant) {
            for column in &mut relation.columns {
                column.identity = None;
            }
        }
    }
    super::super::auxiliary::detach_partition_triggers(state, &parent, &key);
}

mod inheritance;
pub(super) use inheritance::set_inheritance;
