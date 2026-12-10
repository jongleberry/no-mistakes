use super::{Kind, SqlQualifiedName, SqlSchemaConstraintDef};
use crate::schema_state::{SqlSchemaCreateTable, SqlSchemaTableMutation};

pub(in crate::schema_state::replay) fn depends_on_search_path(kind: &Kind) -> bool {
    match kind {
        Kind::AlterTable {
            table, mutation, ..
        } => {
            unqualified(table)
                || mutation.other_relation().is_some_and(unqualified)
                || matches!(
                    mutation,
                    SqlSchemaTableMutation::SetColumnType {
                        type_name: Some(name), ..
                    } if unqualified(name)
                )
        }
        Kind::AttachIndex(index) => unqualified(&index.parent) || unqualified(&index.partition),
        Kind::Auxiliary(event) => super::super::auxiliary::depends_on_search_path(event),
        Kind::CreateTable(table) => create_table_depends_on_search_path(table),
        Kind::AddColumn {
            table,
            column,
            constraints,
            ..
        } => {
            unqualified(table)
                || column.type_name.as_ref().is_some_and(unqualified)
                || constraints
                    .iter()
                    .filter_map(foreign_key_target)
                    .any(unqualified)
        }
        Kind::AddConstraint {
            table,
            constraint,
            guard,
            ..
        } => {
            unqualified(table)
                || foreign_key_target(constraint).is_some_and(unqualified)
                || guard.as_ref().is_some_and(|guard| {
                    !guard.catalog_qualified || guard.relation.as_ref().is_some_and(unqualified)
                })
        }
        Kind::CreateSequence { .. } | Kind::AlterSequenceOwner { .. } => {
            ownership_depends_on_search_path(kind)
        }
        Kind::OpaqueAlter {
            table, partition, ..
        } => unqualified(table) || partition.iter().any(unqualified),
        Kind::Opaque {
            table_presence: crate::schema_state::OpaqueTablePresence::TempTable(_),
            ..
        } => false,
        _ => event_target(kind).is_some_and(unqualified),
    }
}

pub(in crate::schema_state::replay) fn unqualified(name: &SqlQualifiedName) -> bool {
    name.schema.is_none()
}

fn create_table_depends_on_search_path(table: &SqlSchemaCreateTable) -> bool {
    std::iter::once(&table.table)
        .filter(|target| !table.temporary && unqualified(target))
        .chain(table.partition_of.iter().filter(|t| unqualified(t)))
        .chain(table.inherits.iter().filter(|t| unqualified(t)))
        .chain(
            table
                .likes
                .iter()
                .map(|like| &like.source)
                .filter(|t| unqualified(t)),
        )
        .chain(
            table
                .constraints
                .iter()
                .filter_map(foreign_key_target)
                .filter(|t| unqualified(t)),
        )
        .next()
        .is_some()
        || table
            .columns
            .iter()
            .filter_map(|column| column.type_name.as_ref())
            .any(unqualified)
}

fn foreign_key_target(constraint: &SqlSchemaConstraintDef) -> Option<&SqlQualifiedName> {
    match constraint {
        SqlSchemaConstraintDef::ForeignKey {
            referenced_table, ..
        } => Some(referenced_table),
        _ => None,
    }
}

fn ownership_depends_on_search_path(kind: &Kind) -> bool {
    let (name_dependent, owner) = match kind {
        Kind::CreateSequence {
            temporary,
            name,
            owned_by,
            ..
        } => (
            !temporary && unqualified(name),
            owned_by.as_ref().and_then(Option::as_ref),
        ),
        Kind::AlterSequenceOwner { name, owner, .. } => (unqualified(name), owner.as_ref()),
        _ => unreachable!("only sequence ownership events"),
    };
    name_dependent || owner.is_some_and(|parts| parts.len() == 2)
}

fn event_target(kind: &Kind) -> Option<&SqlQualifiedName> {
    match kind {
        Kind::ValidateConstraint { table, .. }
        | Kind::SetColumnDefault { table, .. }
        | Kind::SetColumnNotNull { table, .. }
        | Kind::AddColumnIdentity { table, .. }
        | Kind::DropTable { table, .. }
        | Kind::CommentTable { table, .. }
        | Kind::CommentColumn { table, .. } => Some(table),
        Kind::RenameIndex(index) => Some(&index.name),
        Kind::CreateIndex(index) => Some(&index.table),
        Kind::DropIndex { name, .. }
        | Kind::DropSequence { name, .. }
        | Kind::ConditionalDropIndex(name)
        | Kind::OpaqueIndex { name, .. } => Some(name),
        Kind::Opaque { target, .. } => target.as_ref(),
        _ => None,
    }
}
