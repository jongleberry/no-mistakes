use super::columns::{extract_column, extract_table_constraint, identity_kind};
use super::{expression_details::opaque_alter, qualified_name};
use crate::idents::ident_key;
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};
use crate::schema_state::model::SchemaCoverageCategory;
use sqlparser::ast::{AlterColumnOperation, AlterTable, AlterTableOperation};

pub(super) fn extract_alter_table(
    alter: &AlterTable,
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
) {
    let Some(table) = qualified_name(&alter.name) else {
        return;
    };
    for operation in &alter.operations {
        let mut kind = match operation {
            AlterTableOperation::AddColumn {
                column_def,
                if_not_exists,
                ..
            } => {
                let (column, constraints) = extract_column(column_def, line);
                SqlSchemaEventKind::AddColumn {
                    table: table.clone(),
                    table_if_exists: alter.if_exists,
                    if_not_exists: *if_not_exists,
                    column,
                    constraints,
                }
            }
            AlterTableOperation::AddConstraint {
                constraint,
                not_valid,
            } => match extract_table_constraint(constraint, !*not_valid, line) {
                Some(constraint) => SqlSchemaEventKind::AddConstraint {
                    table: table.clone(),
                    table_if_exists: alter.if_exists,
                    constraint,
                },
                None => opaque_alter(
                    &table,
                    vec![
                        SchemaCoverageCategory::Columns,
                        SchemaCoverageCategory::Constraints,
                        SchemaCoverageCategory::Indexes,
                    ],
                    "unmodeled ADD CONSTRAINT",
                ),
            },
            AlterTableOperation::ValidateConstraint { name } => {
                SqlSchemaEventKind::ValidateConstraint {
                    table: table.clone(),
                    name: ident_key(name),
                }
            }
            AlterTableOperation::AlterColumn { column_name, op } => {
                extract_alter_column(&table, &ident_key(column_name), op)
            }
            AlterTableOperation::OwnerTo { .. } => continue,
            other => unmodeled_alter_operation(&table, other),
        };
        if let SqlSchemaEventKind::Opaque {
            categories, reason, ..
        } = kind
        {
            let partition = match operation {
                AlterTableOperation::AttachPartitionOf { partition, .. }
                | AlterTableOperation::DetachPartitionOf { partition, .. } => {
                    qualified_name(partition)
                }
                _ => None,
            };
            kind = SqlSchemaEventKind::OpaqueAlter {
                table: table.clone(),
                if_exists: alter.if_exists,
                categories,
                reason,
                partition,
                invalidate_incoming_foreign_keys: matches!(
                    operation,
                    AlterTableOperation::DropConstraint {
                        drop_behavior: Some(sqlparser::ast::DropBehavior::Cascade),
                        ..
                    } | AlterTableOperation::RenameColumn { .. }
                        | AlterTableOperation::RenameTable { .. }
                        | AlterTableOperation::DropColumn {
                            drop_behavior: Some(sqlparser::ast::DropBehavior::Cascade),
                            ..
                        }
                ),
            };
        }
        out.push(SqlSchemaEvent {
            line,
            source_order: source_order.to_vec(),
            kind,
        });
    }
}

fn extract_alter_column(
    table: &SqlQualifiedName,
    column: &str,
    op: &AlterColumnOperation,
) -> SqlSchemaEventKind {
    let col = column.to_string();
    match op {
        AlterColumnOperation::SetDefault { value } => SqlSchemaEventKind::SetColumnDefault {
            table: table.clone(),
            column: col,
            default_expression: Some(value.to_string()),
        },
        AlterColumnOperation::DropDefault => SqlSchemaEventKind::SetColumnDefault {
            table: table.clone(),
            column: col,
            default_expression: None,
        },
        AlterColumnOperation::SetNotNull => SqlSchemaEventKind::SetColumnNotNull {
            table: table.clone(),
            column: col,
            not_null: true,
        },
        AlterColumnOperation::DropNotNull => SqlSchemaEventKind::SetColumnNotNull {
            table: table.clone(),
            column: col,
            not_null: false,
        },
        AlterColumnOperation::AddGenerated { generated_as, .. } => {
            SqlSchemaEventKind::AddColumnIdentity {
                table: table.clone(),
                column: col,
                identity: identity_kind(*generated_as),
            }
        }
        _ => opaque_alter(
            table,
            vec![SchemaCoverageCategory::Columns],
            "unmodeled ALTER COLUMN operation",
        ),
    }
}

fn unmodeled_alter_operation(
    table: &SqlQualifiedName,
    op: &AlterTableOperation,
) -> SqlSchemaEventKind {
    use AlterTableOperation as Op;
    use SchemaCoverageCategory as Cat;
    let part_cats = || {
        vec![
            Cat::Columns,
            Cat::Constraints,
            Cat::Indexes,
            Cat::Partitions,
        ]
    };
    let (categories, reason) = match op {
        Op::DropColumn { .. } => (
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            "unmodeled ALTER TABLE column mutation",
        ),
        Op::RenameColumn { .. } => (part_cats(), "unmodeled ALTER TABLE column rename"),
        Op::RenameTable { .. } => (Cat::ALL.to_vec(), "unmodeled ALTER TABLE RENAME"),
        Op::DropConstraint { .. } => (
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            "unmodeled ALTER TABLE constraint drop",
        ),
        Op::RenameConstraint { .. } => (
            vec![Cat::Constraints, Cat::Indexes],
            "unmodeled ALTER TABLE constraint mutation",
        ),
        Op::AttachPartition { .. }
        | Op::AttachPartitionOf { .. }
        | Op::DetachPartitionOf { .. }
        | Op::NoInherit { .. } => (
            vec![Cat::Partitions],
            "unmodeled ALTER TABLE partition mutation",
        ),
        Op::Inherit { .. } => (part_cats(), "unmodeled ALTER TABLE INHERIT"),
        Op::EnableRowLevelSecurity
        | Op::DisableRowLevelSecurity
        | Op::ForceRowLevelSecurity
        | Op::NoForceRowLevelSecurity => (vec![Cat::Rls], "unmodeled ALTER TABLE RLS mutation"),
        Op::EnableTrigger { .. }
        | Op::DisableTrigger { .. }
        | Op::EnableAlwaysTrigger { .. }
        | Op::EnableReplicaTrigger { .. } => (
            vec![Cat::Triggers],
            "unmodeled ALTER TABLE trigger mutation",
        ),
        _ => (
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            "unmodeled ALTER TABLE operation",
        ),
    };
    opaque_alter(table, categories, reason)
}
