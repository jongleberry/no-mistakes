use crate::idents::ident_key;
use crate::schema_state::events::SqlSchemaTableMutation as Mutation;
use crate::schema_state::extract::qualified_name;
use crate::schema_state::pg_type::{format_pg_type, lookup_name};
use sqlparser::ast::{
    AlterColumnOperation, AlterTableOperation, DropBehavior, ForValues, RenameTableNameKind,
    TableConstraint,
};

pub(super) fn in_execution_order(
    operations: &[AlterTableOperation],
) -> impl Iterator<Item = &AlterTableOperation> {
    operations
        .iter()
        .filter(|op| in_drop_pass(op))
        .chain(operations.iter().filter(|op| !in_drop_pass(op)))
}

fn in_drop_pass(op: &AlterTableOperation) -> bool {
    matches!(
        op,
        AlterTableOperation::DropColumn { .. }
            | AlterTableOperation::DropConstraint { .. }
            | AlterTableOperation::AlterColumn {
                op: AlterColumnOperation::DropNotNull,
                ..
            }
    )
}

pub(super) fn extract(operation: &AlterTableOperation) -> Option<Mutation> {
    use AlterTableOperation as Op;
    Some(match operation {
        Op::AlterColumn {
            column_name,
            op: AlterColumnOperation::SetDataType { data_type, .. },
        } => Mutation::SetColumnType {
            column: ident_key(column_name),
            data_type: format_pg_type(data_type),
            type_name: lookup_name(data_type),
        },
        Op::DropColumn {
            column_names,
            if_exists,
            drop_behavior,
            ..
        } => Mutation::DropColumns {
            columns: column_names.iter().map(ident_key).collect(),
            if_exists: *if_exists,
            cascade: *drop_behavior == Some(DropBehavior::Cascade),
        },
        Op::RenameColumn {
            old_column_name,
            new_column_name,
        } => Mutation::RenameColumn {
            old: ident_key(old_column_name),
            new: ident_key(new_column_name),
        },
        Op::RenameTable {
            table_name: RenameTableNameKind::To(name),
        } => Mutation::RenameTable {
            new: qualified_name(name)?.name,
        },
        Op::AddConstraint {
            constraint:
                TableConstraint::PrimaryKeyUsingIndex(index) | TableConstraint::UniqueUsingIndex(index),
            ..
        } => Mutation::AddConstraintUsingIndex {
            name: index.name.as_ref().map(ident_key),
            index: ident_key(&index.index_name),
            primary: matches!(
                operation,
                Op::AddConstraint {
                    constraint: TableConstraint::PrimaryKeyUsingIndex(_),
                    ..
                }
            ),
            deferrable: crate::schema_state::extract::columns::is_deferrable(
                index.characteristics.as_ref(),
            ),
        },
        Op::DropConstraint {
            name,
            if_exists,
            drop_behavior,
        } => Mutation::DropConstraint {
            name: ident_key(name),
            if_exists: *if_exists,
            cascade: *drop_behavior == Some(DropBehavior::Cascade),
        },
        Op::RenameConstraint { old_name, new_name } => Mutation::RenameConstraint {
            old: ident_key(old_name),
            new: ident_key(new_name),
        },
        Op::AttachPartitionOf {
            partition,
            for_values,
        } => Mutation::AttachPartition {
            partition: qualified_name(partition)?,
            default: matches!(for_values, ForValues::Default),
        },
        Op::DetachPartitionOf { partition, .. } => Mutation::DetachPartition {
            partition: qualified_name(partition)?,
        },
        Op::Inherit { parent } => Mutation::Inherit {
            parent: qualified_name(parent)?,
        },
        Op::NoInherit { parent } => Mutation::NoInherit {
            parent: qualified_name(parent)?,
        },
        _ => return None,
    })
}

pub(super) fn partition_target(
    operation: &AlterTableOperation,
) -> Option<crate::schema_state::SqlQualifiedName> {
    match operation {
        AlterTableOperation::AttachPartitionOf { partition, .. }
        | AlterTableOperation::DetachPartitionOf { partition, .. } => qualified_name(partition),
        AlterTableOperation::Inherit { parent } | AlterTableOperation::NoInherit { parent } => {
            qualified_name(parent)
        }
        _ => None,
    }
}
