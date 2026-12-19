use super::scope::{
    conditional_add_column, conditional_scope, conditional_table_change,
    make_named_mutation_conditional,
};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaEvent,
    SqlSchemaEventKind as Kind, SqlSchemaTableMutation as Mutation,
};

pub(in crate::migration) fn record_uncertainty(events: &mut [SqlSchemaEvent]) {
    let cats = || vec![Cat::Columns, Cat::Constraints, Cat::Indexes];
    for event in events {
        match &mut event.kind {
            Kind::Opaque { .. }
            | Kind::OpaqueTypeInventory
            | Kind::OpaqueAlter { .. }
            | Kind::OpaqueIndex { .. }
            | Kind::ConditionalDropIndex { .. }
            | Kind::UnknownSearchPath { .. } => {}
            Kind::CreateSchema { conditional, .. } => *conditional = true,
            Kind::CommentColumn { conditional, .. }
            | Kind::DiscardTemp { conditional }
            | Kind::ForeignServer { conditional, .. }
            | Kind::DropTable {
                cascade: true,
                table:
                    crate::schema_state::SqlQualifiedName {
                        schema: Some(_), ..
                    },
                conditional,
                ..
            }
            | Kind::DropTable {
                foreign: true,
                conditional,
                ..
            } => {
                *conditional = true;
            }
            Kind::DropIndex { name, cascade, .. } => {
                event.kind = Kind::ConditionalDropIndex {
                    name: name.clone(),
                    cascade: *cascade,
                };
            }
            Kind::SearchPath { local, .. } => {
                event.kind = Kind::UnknownSearchPath {
                    local: Some(*local),
                };
            }
            Kind::AlterTable {
                mutation:
                    Mutation::DetachPartition { conditional, .. }
                    | Mutation::AttachPartition { conditional, .. }
                    | Mutation::MoveForeignTable { conditional, .. },
                ..
            } => *conditional = true,
            Kind::CreateTable(create) if create.partition_of.is_some() => create.conditional = true,
            Kind::AlterTable {
                table,
                if_exists,
                only,
                mutation,
            } => {
                event.kind = Kind::OpaqueAlter {
                    table: table.clone(),
                    if_exists: *if_exists,
                    only: *only,
                    categories: mutation.affected_categories(),
                    reason: "conditional ALTER TABLE statement may execute".to_string(),
                    partition: mutation.other_relation().cloned(),
                    attaches_partition: matches!(
                        mutation,
                        crate::schema_state::SqlSchemaTableMutation::AttachPartition { .. }
                    ),
                    invalidate_incoming_foreign_keys: mutation.may_change_incoming_foreign_keys(),
                    rename_target: match mutation {
                        crate::schema_state::SqlSchemaTableMutation::RenameTable { new } => {
                            Some(new.clone())
                        }
                        _ => None,
                    },
                    displaced_columns: match mutation {
                        Mutation::DropColumns { columns, .. } => columns.clone(),
                        Mutation::RenameColumn { old, .. } => vec![old.clone()],
                        _ => Vec::new(),
                    },
                    introduced_column: match mutation {
                        Mutation::RenameColumn { new, .. } => Some(new.clone()),
                        _ => None,
                    },
                    preserves_namespace: false,
                };
            }
            Kind::AddColumn {
                table,
                table_if_exists,
                only,
                column,
                constraints,
                ..
            } => {
                event.kind =
                    conditional_add_column(table, *table_if_exists, *only, column, constraints);
            }
            Kind::AddConstraint {
                table,
                table_if_exists,
                only,
                constraint,
                ..
            } => {
                event.kind = conditional_table_change(
                    table,
                    *table_if_exists,
                    *only,
                    constraint.affected_categories(),
                    false,
                );
            }
            Kind::SetColumnDefault { table, only, .. } => {
                event.kind =
                    conditional_table_change(table, false, *only, vec![Cat::Columns], false);
            }
            Kind::SetColumnNotNull { table, only, .. } => {
                event.kind = conditional_table_change(table, false, *only, cats(), false);
            }
            Kind::ValidateConstraint { table, only, .. } => {
                event.kind =
                    conditional_table_change(table, false, *only, vec![Cat::Constraints], false);
            }
            Kind::RenameIndex(index) => {
                let mut index = index.clone();
                index.conditional = true;
                event.kind = Kind::RenameIndex(index);
            }
            Kind::AttachIndex(index) => {
                let mut index = index.clone();
                index.conditional = true;
                event.kind = Kind::AttachIndex(index);
            }
            kind => {
                if let Kind::Auxiliary(auxiliary) = kind {
                    if let Auxiliary::RenameView { conditional, .. }
                    | Auxiliary::SetViewSchema { conditional, .. }
                    | Auxiliary::DropView { conditional, .. }
                    | Auxiliary::RenameFunction { conditional, .. }
                    | Auxiliary::CreateDomain { conditional, .. }
                    | Auxiliary::DropDomain { conditional, .. } = auxiliary.as_mut()
                    {
                        *conditional = true;
                        continue;
                    }
                    if let Auxiliary::CreateView(view) = auxiliary.as_mut() {
                        view.conditional = true;
                        continue;
                    }
                    if let Auxiliary::Comment {
                        object_type,
                        conditional,
                        ..
                    } = auxiliary.as_mut()
                    {
                        if *object_type != sqlparser::ast::CommentObject::Index {
                            *conditional = true;
                            continue;
                        }
                    }
                    if let Some(conditional) = make_named_mutation_conditional(auxiliary) {
                        event.kind = Kind::Auxiliary(Box::new(conditional));
                        continue;
                    }
                }
                let opaque_query = matches!(kind, Kind::CreateTable(create) if create.opaque_query);
                let (target, categories, table_presence) = conditional_scope(kind);
                event.kind = Kind::Opaque {
                    target: target.cloned(),
                    categories,
                    reason: "conditional schema statement may execute".to_string(),
                    table_presence,
                    opaque_query,
                };
            }
        }
    }
}
