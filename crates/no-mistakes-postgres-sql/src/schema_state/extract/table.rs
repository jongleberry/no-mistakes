use super::columns::{extract_column, extract_table_constraint};
use super::qualified_name;
use crate::schema_state::events::SqlSchemaCreateTable;
use sqlparser::ast::CreateTable;

pub(super) fn extract_create_table(
    table: &CreateTable,
    line: usize,
) -> Option<SqlSchemaCreateTable> {
    let name = qualified_name(&table.name)?;
    let mut columns = Vec::with_capacity(table.columns.len());
    let mut constraints = Vec::new();
    for col in &table.columns {
        let (col_def, col_constraints) = extract_column(col, line);
        columns.push(col_def);
        constraints.extend(col_constraints);
    }
    for constraint in &table.constraints {
        if let Some(def) = extract_table_constraint(constraint, true, line) {
            constraints.push(def);
        }
    }
    let opaque_column_reason = opaque_create_reason(table);
    Some(SqlSchemaCreateTable {
        table: name,
        temporary: table.temporary,
        if_not_exists: table.if_not_exists,
        partitioned: table.partition_by.is_some(),
        partition_key: table.partition_by.as_ref().map(ToString::to_string),
        partition_of: table.partition_of.as_ref().and_then(qualified_name),
        inherits: table
            .inherits
            .iter()
            .flatten()
            .filter_map(qualified_name)
            .collect(),
        columns_complete: opaque_column_reason.is_none(),
        opaque_column_reason,
        columns,
        constraints,
    })
}

fn opaque_create_reason(table: &CreateTable) -> Option<String> {
    if table.query.is_some() {
        Some("CREATE TABLE AS SELECT columns are not statically enumerated".to_string())
    } else if table.like.is_some() {
        Some("CREATE TABLE LIKE copies columns from another relation".to_string())
    } else if table.clone.is_some() {
        Some("CREATE TABLE CLONE copies columns from another relation".to_string())
    } else if table.inherits.is_some() {
        Some("CREATE TABLE INHERITS copies parent columns".to_string())
    } else if table.partition_of.is_some() {
        Some("CREATE TABLE PARTITION OF inherits parent columns".to_string())
    } else {
        None
    }
}
