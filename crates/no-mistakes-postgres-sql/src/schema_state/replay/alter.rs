use super::resolve;
use crate::schema_state::removals::Before;
use crate::schema_state::{
    SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaTableMutation as Mutation,
};

mod columns;
mod constraints;
pub(super) mod expressions;
mod index_constraints;
pub(super) mod inherited_additions;
pub(super) use index_constraints::rename as rename_index;
pub(super) mod partition;
mod relocate;
pub(in crate::schema_state) use partition::AttachmentCoverage;
pub(super) use relocate::rename_relation;

type RelationKey = (String, String);
pub(super) fn apply(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    if_exists: bool,
    only: bool,
    mutation: &Mutation,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, table) else {
        if let Mutation::RenameTable { new } = mutation {
            super::apply_table::record_unresolved_rename(state, table, if_exists, new, provenance);
        }
        if if_exists {
            partition::mark_unresolved_attachment(state, mutation, provenance);
        }
        if !if_exists
            || (state.has_relation_opacity() && mutation.may_change_incoming_foreign_keys())
        {
            resolve::apply_opaque(
                state,
                None,
                &mutation.affected_categories(),
                "ALTER TABLE target cannot be resolved statically",
                provenance,
            );
        }
        return;
    };
    match mutation {
        Mutation::SetColumnType {
            column,
            data_type,
            type_name,
            catalog_array,
        } => {
            let targets = mutation_targets(state, key, only);
            let type_name = type_name.as_ref();
            columns::set_type(
                state,
                targets,
                column,
                data_type,
                type_name,
                catalog_array.as_deref(),
                provenance,
            );
        }
        Mutation::DropColumns {
            columns, cascade, ..
        } => {
            let before = Before::of(state, &key, provenance);
            columns::drop(state, key, columns, only, *cascade, provenance);
            before.record(state);
        }
        Mutation::RenameColumn { old, new } => {
            let targets = mutation_targets(state, key, only);
            columns::rename(state, &targets, old, new, provenance);
        }
        Mutation::RenameTable { new } => {
            rename_relation(state, key, new, table.schema.is_some(), provenance);
        }
        Mutation::MoveForeignTable {
            schema,
            conditional,
        } => {
            let new = (schema.clone(), key.1.clone());
            if state.relations[&key].kind != crate::schema_state::SchemaRelationKind::ForeignTable {
                return;
            }
            if *conditional {
                super::apply_table::invalidate_dropped_name(state, Some(schema), &table.name);
                if !super::scope::partition_rename::retain_candidates(state, &key, new, provenance)
                {
                    resolve::apply_opaque(
                        state,
                        Some(table),
                        &mutation.affected_categories(),
                        "conditional foreign table move may change relation identity",
                        provenance,
                    );
                }
            } else {
                relocate::relocate_relation(state, key, new, table.schema.is_some(), provenance);
            }
        }
        Mutation::DropConstraint {
            name,
            if_exists,
            cascade,
        } => {
            let before = Before::of(state, &key, provenance);
            constraints::drop(state, key, name, only, *if_exists, *cascade, provenance);
            before.record(state);
        }
        Mutation::AddConstraintUsingIndex {
            name,
            index,
            primary,
            deferrable,
        } => {
            let primary_columns = index_constraints::promote(
                state,
                &key,
                index,
                name.as_deref(),
                *primary,
                *deferrable,
                provenance,
            );
            if let Some(columns) = primary_columns.filter(|_| !only) {
                inherited_additions::propagate_not_null(state, &key, &columns);
            }
        }
        Mutation::RenameConstraint { old, new } => {
            constraints::rename(state, key, old, new, only, provenance);
        }
        Mutation::AttachPartition {
            partition,
            default,
            conditional,
        } => {
            partition::attach(state, key, partition, (*default, *conditional), provenance);
        }
        Mutation::DetachPartition {
            partition,
            conditional,
        } => {
            partition::detach(state, key, partition, *conditional, provenance);
        }
        Mutation::Inherit { parent } => {
            partition::set_inheritance(state, key, parent, true, provenance);
        }
        Mutation::NoInherit { parent } => {
            partition::set_inheritance(state, key, parent, false, provenance);
        }
    }
}

pub(super) fn drop_column_cascade(
    state: &mut SchemaState,
    relation: &RelationKey,
    column: &str,
    provenance: &SchemaProvenance,
) {
    columns::drop_column(state, relation, column, false, true, provenance);
}

fn mutation_targets(state: &SchemaState, key: RelationKey, only: bool) -> Vec<RelationKey> {
    if only {
        vec![key]
    } else {
        resolve::descendant_closure(state, key, true)
    }
}

pub(super) use columns::referenced_key_columns;
pub(super) use constraints::{drop_partition_indexes, drop_referencing_foreign_keys};
