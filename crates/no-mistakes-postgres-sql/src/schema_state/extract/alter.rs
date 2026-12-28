use super::columns::{extract_column, extract_table_constraint, identity_kind};
use super::{expression_details::opaque_alter, qualified_name};
use crate::idents::ident_key;
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};
use crate::schema_state::model::{harmless::UNMODELED_ADD_CONSTRAINT, SchemaCoverageCategory};
use sqlparser::ast::{AlterColumnOperation, AlterTable, AlterTableOperation};

mod mutations;

pub(super) fn extract_alter_table(
    alter: &AlterTable,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
) {
    let Some(table) = qualified_name(&alter.name) else {
        return;
    };
    let noninheritable = crate::parse::noninheritable_inline_not_null_columns(tokens);
    let mut addition = 0;
    for operation in mutations::in_execution_order(&alter.operations) {
        if let Some(event) =
            super::auxiliary::relation::alter(&table, alter.if_exists, alter.only, operation)
        {
            out.push(SqlSchemaEvent::at(
                line,
                source_order.to_vec(),
                SqlSchemaEventKind::Auxiliary(Box::new(event)),
            ));
            continue;
        }
        if let Some(mutation) = mutations::extract(operation) {
            out.push(SqlSchemaEvent::at(
                line,
                source_order.to_vec(),
                SqlSchemaEventKind::AlterTable {
                    table: table.clone(),
                    if_exists: alter.if_exists,
                    only: alter.only,
                    mutation,
                },
            ));
            continue;
        }
        let mut kind = match operation {
            AlterTableOperation::AddColumn {
                column_def,
                if_not_exists,
                ..
            } => {
                let (mut column, constraints) = extract_column(column_def, line);
                column.not_null_no_inherit = noninheritable.contains(&column_def.name.span.start);
                addition += 1;
                SqlSchemaEventKind::AddColumn {
                    addition,
                    table: table.clone(),
                    table_if_exists: alter.if_exists,
                    only: alter.only,
                    if_not_exists: *if_not_exists,
                    catalog_guard: false,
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
                    only: alter.only,
                    constraint,
                    guard: None,
                },
                None => opaque_alter(
                    &table,
                    vec![
                        SchemaCoverageCategory::Columns,
                        SchemaCoverageCategory::Constraints,
                        SchemaCoverageCategory::Indexes,
                    ],
                    UNMODELED_ADD_CONSTRAINT,
                ),
            },
            AlterTableOperation::ValidateConstraint { name } => {
                SqlSchemaEventKind::ValidateConstraint {
                    table: table.clone(),
                    only: alter.only,
                    name: ident_key(name),
                }
            }
            AlterTableOperation::AlterColumn { column_name, op } => {
                extract_alter_column(&table, &ident_key(column_name), alter.only, op)
            }
            AlterTableOperation::OwnerTo { .. } => continue,
            other => unmodeled_alter_operation(&table, other),
        };
        if let SqlSchemaEventKind::Opaque {
            categories, reason, ..
        } = kind
        {
            kind = SqlSchemaEventKind::OpaqueAlter {
                table: table.clone(),
                if_exists: alter.if_exists,
                only: alter.only,
                categories,
                reason,
                partition: None,
                attaches_partition: false,
                invalidate_incoming_foreign_keys: false,
                rename_target: None,
                displaced_columns: Vec::new(),
                introduced_column: None,
                preserves_namespace: false,
            };
        }
        out.push(SqlSchemaEvent::at(line, source_order.to_vec(), kind));
    }
}

fn extract_alter_column(
    table: &SqlQualifiedName,
    column: &str,
    only: bool,
    op: &AlterColumnOperation,
) -> SqlSchemaEventKind {
    let col = column.to_string();
    match op {
        AlterColumnOperation::SetDefault { value } => SqlSchemaEventKind::SetColumnDefault {
            table: table.clone(),
            only,
            column: col,
            default_expression: Some(Box::new(value.clone())),
        },
        AlterColumnOperation::DropDefault => SqlSchemaEventKind::SetColumnDefault {
            table: table.clone(),
            only,
            column: col,
            default_expression: None,
        },
        AlterColumnOperation::SetNotNull => SqlSchemaEventKind::SetColumnNotNull {
            table: table.clone(),
            only,
            column: col,
            not_null: true,
        },
        AlterColumnOperation::DropNotNull => SqlSchemaEventKind::SetColumnNotNull {
            table: table.clone(),
            only,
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
        Op::RenameTable { .. } => (Cat::ALL.to_vec(), "unmodeled ALTER TABLE RENAME"),
        Op::AttachPartition { .. }
        | Op::AttachPartitionOf { .. }
        | Op::DetachPartitionOf { .. }
        | Op::NoInherit { .. } => (
            vec![Cat::Partitions],
            "unmodeled ALTER TABLE partition mutation",
        ),
        Op::Inherit { .. } => (part_cats(), "unmodeled ALTER TABLE INHERIT"),
        _ => (
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            "unmodeled ALTER TABLE operation",
        ),
    };
    opaque_alter(table, categories, reason)
}
