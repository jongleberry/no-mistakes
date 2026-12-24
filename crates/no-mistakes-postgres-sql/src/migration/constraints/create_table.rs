use super::{fk_metadata, SqlForeignKeyMetadata, SqlSchemaFileFacts};
use sqlparser::ast::{ColumnOption, Spanned, TableConstraint};

pub(crate) fn collect_create_table(
    line: usize,
    source_order: usize,
    qualified_name: &str,
    table_name: &str,
    table: &sqlparser::ast::CreateTable,
    facts: &mut SqlSchemaFileFacts,
) {
    facts
        .indexes
        .extend(super::super::indexes::covering_from_table(
            qualified_name,
            table,
            line,
            source_order,
        ));
    collect_create_table_fks(line, table_name, table, &mut facts.foreign_keys);
}

fn collect_create_table_fks(
    line: usize,
    table_name: &str,
    table: &sqlparser::ast::CreateTable,
    foreign_keys: &mut Vec<SqlForeignKeyMetadata>,
) {
    for column in &table.columns {
        for option in &column.options {
            if let ColumnOption::ForeignKey(fk) = &option.option {
                // Inline FK directives belong to the declaration, not the CREATE head.
                let declaration_line = fk.span().start.line as usize;
                foreign_keys.push(fk_metadata(
                    table_name,
                    Some(&column.name.value),
                    fk,
                    if declaration_line == 0 {
                        line
                    } else {
                        declaration_line
                    },
                ));
            }
        }
    }
    for constraint in &table.constraints {
        if let TableConstraint::ForeignKey(fk) = constraint {
            foreign_keys.push(fk_metadata(table_name, None, fk, line));
        }
    }
}
