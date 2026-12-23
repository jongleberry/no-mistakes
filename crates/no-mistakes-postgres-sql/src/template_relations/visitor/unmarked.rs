//! Names the syntax tree does not mark as relations, and statements that may
//! hold more of them.
use crate::access::SqlAccess;
use sqlparser::ast::{
    AlterTableOperation, ColumnOption, ColumnOptionDef, CopySource, CreateTableLikeKind,
    ObjectName, ObjectNamePart, ObjectType, RenameTableNameKind, Statement, TableConstraint,
};
use std::borrow::{Borrow, Cow};

/// Unmarked names with what the statement does to each.
pub(super) fn names(statement: &Statement) -> Vec<(Cow<'_, ObjectName>, SqlAccess)> {
    let read = |name| (Cow::Borrowed(name), SqlAccess::Read);
    match statement {
        Statement::Drop {
            object_type: ObjectType::Table | ObjectType::View | ObjectType::MaterializedView,
            names,
            ..
        } => names
            .iter()
            .map(|name| (Cow::Borrowed(name), SqlAccess::Write))
            .collect(),
        Statement::Copy {
            source: CopySource::Table { table_name, .. },
            to,
            ..
        } => vec![(
            Cow::Borrowed(table_name),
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
            (table.columns.iter())
                .flat_map(|definition| column(&definition.options))
                .chain(table.constraints.iter().filter_map(constraint))
                .chain(like)
                .chain(parents)
                .chain(&table.partition_of)
                .map(read)
                .collect()
        }
        Statement::AlterTable(alter) => (alter.operations.iter())
            .flat_map(|operation| altered(&alter.name, operation))
            .collect(),
        _ => Vec::new(),
    }
}

fn altered<'a>(
    table: &ObjectName,
    operation: &'a AlterTableOperation,
) -> Vec<(Cow<'a, ObjectName>, SqlAccess)> {
    use AlterTableOperation as Op;
    let read = |name| (Cow::Borrowed(name), SqlAccess::Read);
    let write = |name| (Cow::Borrowed(name), SqlAccess::Write);
    match operation {
        Op::AddColumn { column_def, .. } => column(&column_def.options).map(read).collect(),
        Op::ChangeColumn { options, .. } | Op::ModifyColumn { options, .. } => {
            options.iter().filter_map(foreign).map(read).collect()
        }
        Op::AddConstraint {
            constraint: added, ..
        } => constraint(added).map(read).into_iter().collect(),
        Op::Inherit { parent } | Op::NoInherit { parent } => vec![read(parent)],
        Op::AttachPartitionOf { partition, .. } | Op::DetachPartitionOf { partition, .. } => {
            vec![write(partition)]
        }
        Op::SwapWith { table_name } => vec![write(table_name)],
        Op::RenameTable {
            table_name: RenameTableNameKind::As(new) | RenameTableNameKind::To(new),
        } => vec![(Cow::Owned(renamed(table, new)), SqlAccess::Write)],
        _ => Vec::new(),
    }
}

/// A new name stays in the schema of the table it renames.
fn renamed(table: &ObjectName, new: &ObjectName) -> ObjectName {
    let mut parts = new.0.clone();
    if parts.len() == 1 && table.0.len() > 1 {
        let mut schema = table.0[table.0.len() - 2].clone();
        // A name is placed where it starts: here, where the new name is written.
        if let (ObjectNamePart::Identifier(schema), Some(name)) = (&mut schema, parts[0].as_ident())
        {
            schema.span = name.span;
        }
        parts.insert(0, schema);
    }
    ObjectName(parts)
}

fn column(options: &[ColumnOptionDef]) -> impl Iterator<Item = &ObjectName> {
    options.iter().filter_map(|option| foreign(&option.option))
}

fn foreign<O: Borrow<ColumnOption>>(option: &O) -> Option<&ObjectName> {
    match option.borrow() {
        ColumnOption::ForeignKey(key) => Some(&key.foreign_table),
        _ => None,
    }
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
            | Statement::AlterView { .. }
            | Statement::Analyze(_)
            | Statement::RefreshMaterializedView(_)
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
