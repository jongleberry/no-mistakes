use super::{resolve, SchemaProvenance, SchemaState, SqlQualifiedName};
use crate::schema_state::events::SqlSchemaAttachIndex;
use crate::schema_state::model::harmless::UNKNOWN_INDEX_PARENT;
use crate::schema_state::SchemaCoverageCategory as Cat;
use std::collections::BTreeSet;

mod coverage;
pub(super) use coverage::incomplete_indexes;
pub(in crate::schema_state::replay) use coverage::prepare_created_index;
pub(in crate::schema_state) use coverage::AttachmentCoverage;

pub(in crate::schema_state::replay) fn attach_index(
    state: &mut SchemaState,
    attach: &SqlSchemaAttachIndex,
    provenance: &SchemaProvenance,
) {
    use super::super::super::indexes_sequences::index_owner;
    let Some(parent) = index_owner(state, &attach.parent) else {
        if !attach.if_exists || state.has_relation_opacity() {
            resolve::apply_opaque(
                state,
                None,
                &[Cat::Indexes],
                UNKNOWN_INDEX_PARENT,
                provenance,
            );
        }
        return;
    };
    let child = index_owner(state, &attach.partition);
    let parent_is_constraint_backed =
        state.relations[&parent].indexes[&attach.parent.name].constraint_backed;
    let link = (
        parent.0.clone(),
        parent.1.clone(),
        attach.parent.name.clone(),
    );
    if let Some(child) = child {
        let relation = state.relations.get_mut(&child).expect("index owner");
        let different_attachment = relation.indexes.iter().any(|(name, index)| {
            name != &attach.partition.name && index.partition_of.as_ref() == Some(&link)
        });
        let index = relation
            .indexes
            .get_mut(&attach.partition.name)
            .expect("existing index");
        if relation.kind != crate::schema_state::SchemaRelationKind::ForeignTable
            && !attach.conditional
            && !different_attachment
            && relation.coverage.partitions.is_proven()
            && relation.partition_of.as_ref() == Some(&parent)
            && index
                .partition_of
                .as_ref()
                .is_none_or(|current| current == &link)
            && (!parent_is_constraint_backed || index.constraint_backed)
        {
            let newly_attached = index.partition_of.is_none();
            index.partition_of = Some(link.clone());
            index.attachment_unknown = false;
            let child_index = (child.0, child.1, attach.partition.name.clone());
            coverage::remember_valid_attachments(state, child_index, link, newly_attached);
            return;
        }
        relation.mark_unknown(
            Cat::Indexes,
            "ALTER INDEX ATTACH PARTITION relationship is unproven",
            provenance,
        );
        let child_key = (relation.schema.clone(), relation.name.clone());
        state.sync_relation_namespace(&child_key);
    }
    let target = SqlQualifiedName {
        schema: Some(parent.0),
        name: parent.1,
    };
    resolve::apply_opaque(
        state,
        Some(&target),
        &[Cat::Indexes],
        "ALTER INDEX ATTACH PARTITION relationship is unproven",
        provenance,
    );
}

pub(in crate::schema_state::replay) fn retain_incomplete_parent_coverage(
    state: &mut SchemaState,
    parents: &[(String, String)],
    provenance: &SchemaProvenance,
) {
    let mut ancestors = BTreeSet::new();
    for parent in parents {
        if state
            .relations
            .get(parent)
            .is_some_and(|relation| !relation.indexes.is_empty())
        {
            let mut current = Some(parent);
            while let Some(key) = current.filter(|key| ancestors.insert((*key).clone())) {
                current = state
                    .relations
                    .get(key)
                    .and_then(|relation| relation.partition_of.as_ref());
            }
        }
    }
    if ancestors.is_empty() {
        return;
    }
    for (schema, table, _) in incomplete_indexes(state) {
        let key = (schema, table);
        if ancestors.contains(&key) {
            state
                .relations
                .get_mut(&key)
                .expect("known index owner")
                .coverage
                .mark_unknown(
                    Cat::Indexes,
                    "partitioned index may remain invalid after removing a partition",
                    provenance,
                );
            state.sync_relation_namespace(&key);
        }
    }
}

pub(in crate::schema_state::replay) fn finish_index_coverage(state: &mut SchemaState) {
    for (schema, table, name) in incomplete_indexes(state) {
        let key = (schema, table);
        let relation = state.relations.get_mut(&key).expect("index owner");
        // Incomplete validation does not add a possible attachment. The scoped
        // removal gap already withholds catalog proof for this index inventory.
        if relation.coverage.index_removals_only() {
            continue;
        }
        let provenance = relation
            .indexes
            .get(&name)
            .expect("incomplete index")
            .provenance
            .clone();
        relation.coverage.mark_unknown(
            Cat::Indexes,
            "partitioned index has incomplete partition attachments",
            &provenance,
        );
        state.sync_relation_namespace(&key);
    }
}
