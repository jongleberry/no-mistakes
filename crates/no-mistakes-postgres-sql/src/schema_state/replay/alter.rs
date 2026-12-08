use super::resolve;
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
mod rename_table;
pub(super) use rename_table::rename_relation;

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
            || (!state.opaque_statements.is_empty() && mutation.may_change_incoming_foreign_keys())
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
        } => {
            let targets = mutation_targets(state, key, only);
            columns::set_type(state, targets, column, data_type, type_name.as_ref());
        }
        Mutation::DropColumns {
            columns, cascade, ..
        } => {
            columns::drop(state, key, columns, only, *cascade, provenance);
        }
        Mutation::RenameColumn { old, new } => {
            let targets = mutation_targets(state, key, only);
            columns::rename(state, &targets, old, new, provenance);
        }
        Mutation::RenameTable { new } => {
            rename_relation(state, key, new, table.schema.is_some(), provenance)
        }
        Mutation::DropConstraint {
            name,
            if_exists,
            cascade,
        } => {
            constraints::drop(state, key, name, only, *if_exists, *cascade, provenance);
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
        Mutation::RenameConstraint { old, new } => constraints::rename(state, key, old, new, only),
        Mutation::AttachPartition { partition, default } => {
            partition::attach(state, key, partition, *default, provenance);
        }
        Mutation::DetachPartition { partition } => {
            partition::detach(state, key, partition, provenance);
        }
        Mutation::Inherit { parent } => {
            partition::set_inheritance(state, key, parent, true, provenance)
        }
        Mutation::NoInherit { parent } => {
            partition::set_inheritance(state, key, parent, false, provenance)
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

pub(super) fn drop_partition_indexes(
    state: &mut SchemaState,
    root: &RelationKey,
    name: &str,
) -> Vec<(RelationKey, Vec<String>)> {
    constraints::drop_partition_indexes(state, root, name)
}

pub(super) use constraints::drop_referencing_foreign_keys;
