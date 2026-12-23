//! Names the syntax tree does not mark as relations, and statements that may
//! hold more of them.
use crate::access::SqlAccess;
use sqlparser::ast::{
    AlterTableOperation, ColumnDef, ColumnOption, CopySource, CreateTableLikeKind, ObjectName,
    ObjectType, Statement, TableConstraint,
};

/// Unmarked names with what the statement does to each.
pub(super) fn names(statement: &Statement) -> Vec<(&ObjectName, SqlAccess)> {
    let read = |name| (name, SqlAccess::Read);
    match statement {
        Statement::Drop {
            object_type: ObjectType::Table | ObjectType::View | ObjectType::MaterializedView,
            names,
            ..
        } => names.iter().map(|name| (name, SqlAccess::Write)).collect(),
        Statement::Copy {
            source: CopySource::Table { table_name, .. },
            to,
            ..
        } => vec![(
            table_name,
            if *to {
                SqlAccess::Read
            } else {
                SqlAccess::Write
            },
        )],
        Statement::CreateTable(table) => {
            let like = table.like.iter().map(|like| match like {
                CreateTableLikeKind::Parenthesized(like) | CreateTableLikeKind::Plain(like) => {
                    &like.name
                }
            });
            let parents = table.inherits.iter().flatten();
            (table.columns.iter().flat_map(column))
                .chain(table.constraints.iter().filter_map(constraint))
                .chain(like)
                .chain(parents)
                .chain(&table.partition_of)
                .map(read)
                .collect()
        }
        Statement::AlterTable(alter) => alter.operations.iter().flat_map(altered).collect(),
        _ => Vec::new(),
    }
}

fn altered(operation: &AlterTableOperation) -> Vec<(&ObjectName, SqlAccess)> {
    let read = |name| (name, SqlAccess::Read);
    match operation {
        AlterTableOperation::AddColumn { column_def, .. } => column(column_def).map(read).collect(),
        AlterTableOperation::AddConstraint {
            constraint: added, ..
        } => constraint(added).map(read).into_iter().collect(),
        AlterTableOperation::Inherit { parent } | AlterTableOperation::NoInherit { parent } => {
            vec![read(parent)]
        }
        AlterTableOperation::AttachPartitionOf { partition, .. }
        | AlterTableOperation::DetachPartitionOf { partition, .. } => {
            vec![(partition, SqlAccess::Write)]
        }
        _ => Vec::new(),
    }
}

fn column(column: &ColumnDef) -> impl Iterator<Item = &ObjectName> {
    column
        .options
        .iter()
        .filter_map(|option| match &option.option {
            ColumnOption::ForeignKey(key) => Some(&key.foreign_table),
            _ => None,
        })
}

fn constraint(constraint: &TableConstraint) -> Option<&ObjectName> {
    match constraint {
        TableConstraint::ForeignKey(key) => Some(&key.foreign_table),
        _ => None,
    }
}

/// Whether every relation such a statement can name is read here. Any other
/// statement that yields no relation may still name one.
pub(super) fn is_read_in_full(statement: &Statement) -> bool {
    matches!(
        statement,
        Statement::Query(_)
            | Statement::Insert(_)
            | Statement::Update(_)
            | Statement::Delete(_)
            | Statement::Merge(_)
            | Statement::Truncate(_)
            | Statement::AlterTable(_)
            | Statement::CreateTable(_)
            | Statement::CreateIndex(_)
            | Statement::CreateView(_)
            | Statement::Copy { .. }
            | Statement::Drop {
                object_type: ObjectType::Table | ObjectType::View | ObjectType::MaterializedView,
                ..
            }
            | Statement::Lock(_)
            | Statement::Explain { .. }
            | Statement::Prepare { .. }
            | Statement::Declare { .. }
            | Statement::Call(_)
            | Statement::Execute { .. }
            | Statement::Set(_)
            | Statement::ShowVariable { .. }
            | Statement::StartTransaction { .. }
            | Statement::Commit { .. }
            | Statement::Rollback { .. }
            | Statement::Savepoint { .. }
            | Statement::ReleaseSavepoint { .. }
            | Statement::NOTIFY { .. }
            | Statement::LISTEN { .. }
            | Statement::UNLISTEN { .. }
    )
}
