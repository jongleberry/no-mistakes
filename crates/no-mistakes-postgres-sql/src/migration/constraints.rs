use super::relation;
mod names;
use crate::idents::ident_key;
use crate::types::{
    SqlAddColumnMetadata, SqlForeignKeyMetadata, SqlNamedConstraint, SqlSchemaFileFacts,
    SqlUnnamedConstraint,
};
pub(super) use names::constraint_name;
use sqlparser::ast::{
    AlterTableOperation, ColumnOption, ForeignKeyConstraint, Spanned, TableConstraint,
};

pub(super) fn collect_create_table_fks(
    line: usize,
    table_name: &str,
    table: &sqlparser::ast::CreateTable,
    foreign_keys: &mut Vec<SqlForeignKeyMetadata>,
) {
    for column in &table.columns {
        for option in &column.options {
            if let ColumnOption::ForeignKey(fk) = &option.option {
                foreign_keys.push(fk_metadata(
                    table_name,
                    Some(&column.name.value),
                    fk,
                    declaration_line(fk, line),
                ));
            }
        }
    }
    for constraint in &table.constraints {
        if let TableConstraint::ForeignKey(fk) = constraint {
            foreign_keys.push(SqlForeignKeyMetadata {
                table_line: Some(line),
                ..fk_metadata(table_name, None, fk, declaration_line(fk, line))
            });
        }
    }
}

/// FK directives belong to the declaration, not the CREATE head. A table-level
/// constraint also keeps the CREATE head line in `table_line`, because an
/// allow comment there covers it too.
fn declaration_line(fk: &ForeignKeyConstraint, statement_line: usize) -> usize {
    match fk.span().start.line as usize {
        0 => statement_line,
        line => line,
    }
}

pub(super) fn collect_alter_table(
    line: usize,
    source_order: usize,
    alter: &sqlparser::ast::AlterTable,
    facts: &mut SqlSchemaFileFacts,
) {
    let table_name = relation(&alter.name);
    let constraint_table = names::table_key(&alter.name);
    let index_table = super::qualified_relation(&alter.name);
    for operation in &alter.operations {
        match operation {
            AlterTableOperation::AddConstraint {
                constraint,
                not_valid,
            } => {
                match constraint {
                    TableConstraint::ForeignKey(fk) => {
                        facts
                            .foreign_keys
                            .push(fk_metadata(&table_name, None, fk, line));
                    }
                    TableConstraint::Unique(unique) => {
                        facts
                            .indexes
                            .push(super::indexes::covering_from_index_columns(
                                &alter.name,
                                &unique.columns,
                                line,
                                source_order,
                            ));
                    }
                    TableConstraint::PrimaryKey(primary) => {
                        facts
                            .indexes
                            .push(super::indexes::covering_from_index_columns(
                                &alter.name,
                                &primary.columns,
                                line,
                                source_order,
                            ));
                    }
                    _ => {}
                }
                if let Some(kind) = unnamed_fk_or_check_kind(constraint) {
                    facts.unnamed_constraints.push(SqlUnnamedConstraint {
                        table_name: table_name.clone(),
                        kind: kind.to_string(),
                        line,
                    });
                }
                if *not_valid {
                    if let Some(name) = constraint_name(constraint).or_else(|| {
                        names::default_check_name(
                            &names::table_unqualified_key(&alter.name),
                            constraint,
                        )
                    }) {
                        facts.not_valid_constraints.push(SqlNamedConstraint {
                            table_name: constraint_table.clone(),
                            name,
                            line,
                        });
                    }
                }
            }
            AlterTableOperation::ValidateConstraint { name } => {
                facts.validated_constraints.push(SqlNamedConstraint {
                    table_name: constraint_table.clone(),
                    name: ident_key(name),
                    line,
                });
            }
            AlterTableOperation::AddColumn { column_def, .. } => {
                facts.add_columns.push(SqlAddColumnMetadata {
                    table_name: index_table.clone(),
                    unqualified_table_name: table_name.clone(),
                    column_name: column_def.name.value.clone(),
                    data_type: column_def.data_type.to_string(),
                    is_generated: column_def.options.iter().any(|option| {
                        matches!(
                            &option.option,
                            ColumnOption::Generated {
                                generation_expr: Some(_),
                                ..
                            }
                        )
                    }),
                    nullable: !column_def
                        .options
                        .iter()
                        .any(|option| matches!(&option.option, ColumnOption::NotNull)),
                    default: column_def.options.iter().find_map(|option| {
                        if let ColumnOption::Default(default) = &option.option {
                            Some(default.to_string())
                        } else {
                            None
                        }
                    }),
                    line,
                });
                for option in &column_def.options {
                    if let ColumnOption::ForeignKey(fk) = &option.option {
                        facts.foreign_keys.push(fk_metadata(
                            &table_name,
                            Some(&column_def.name.value),
                            fk,
                            line,
                        ));
                    }
                }
            }
            _ => {}
        }
    }
}

fn fk_metadata(
    table_name: &str,
    column_name: Option<&str>,
    fk: &ForeignKeyConstraint,
    line: usize,
) -> SqlForeignKeyMetadata {
    let column_names = if fk.columns.is_empty() {
        column_name
            .map(|name| vec![name.to_string()])
            .unwrap_or_default()
    } else {
        fk.columns.iter().map(|ident| ident.value.clone()).collect()
    };
    SqlForeignKeyMetadata {
        table_name: table_name.to_string(),
        column_names,
        referenced_table_name: relation(&fk.foreign_table),
        delete_action: fk.on_delete.as_ref().map(ToString::to_string),
        line,
        table_line: None,
        replay_line: match fk.span().start.line as usize {
            0 => line,
            own => own,
        },
    }
}

fn unnamed_fk_or_check_kind(constraint: &TableConstraint) -> Option<&'static str> {
    match constraint {
        TableConstraint::ForeignKey(fk) if fk.name.is_none() => Some("FOREIGN KEY"),
        TableConstraint::Check(check) if check.name.is_none() => Some("CHECK"),
        _ => None,
    }
}
