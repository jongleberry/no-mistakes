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
pub(in crate::schema_state) use partition::AttachmentCoverage;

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
        Mutation::DetachPartition {
            partition,
            conditional,
        } => {
            partition::detach(state, key, partition, *conditional, provenance);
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

pub(super) fn rename_relation(
    state: &mut SchemaState,
    old: RelationKey,
    name: &str,
    qualified: bool,
    provenance: &SchemaProvenance,
) {
    let mut relation = state.relations.remove(&old).expect("existing target");
    let new = (old.0.clone(), name.to_string());
    let kind = relation.kind;
    relation.name.clone_from(&new.1);
    for index in relation.indexes.values_mut() {
        expressions::render_index(index, &new);
    }
    state.relations.insert(new.clone(), relation);
    super::apply_table::record_rename(state, &old, &new, kind, qualified, provenance);
    super::auxiliary::rename_relation_dependency(state, &old, &new, provenance);
    super::dependencies::invalidate_renamed_relation_expressions(state, old.clone(), provenance);

    for relation in state.relations.values_mut() {
        if relation.possible_replacement_parents.remove(&old) {
            relation.possible_replacement_parents.insert(new.clone());
        }
        for parent in relation
            .partition_of
            .iter_mut()
            .chain(&mut relation.inherited_from)
        {
            if *parent == old {
                parent.clone_from(&new);
            }
        }
        for fk in relation.foreign_keys.values_mut() {
            rename_qualified_relation(&fk.referenced_schema, &mut fk.referenced_table, &old, &new);
        }
        let linked_owners = relation
            .foreign_keys
            .values_mut()
            .filter_map(|fk| fk.partition_of.as_mut())
            .chain(
                relation
                    .indexes
                    .values_mut()
                    .filter_map(|index| index.partition_of.as_mut()),
            );
        for (schema, owner, _) in linked_owners {
            rename_qualified_relation(schema, owner, &old, &new);
        }
    }
    for (schema, owner, _) in state
        .sequences
        .values_mut()
        .filter_map(|sequence| sequence.owned_by.as_mut())
    {
        rename_qualified_relation(schema, owner, &old, &new);
    }
}

fn rename_qualified_relation(
    schema: &str,
    name: &mut String,
    old: &RelationKey,
    new: &RelationKey,
) {
    if schema == old.0 && *name == old.1 {
        name.clone_from(&new.1);
    }
}

pub(super) use constraints::{drop_partition_indexes, drop_referencing_foreign_keys};
