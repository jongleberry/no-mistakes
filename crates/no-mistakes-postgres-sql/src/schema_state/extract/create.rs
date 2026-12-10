use super::{qualified_name, table};
use crate::schema_state::events::{
    OpaqueTablePresence, SqlSchemaCreateTable, SqlSchemaEvent, SqlSchemaEventKind,
};
use crate::schema_state::model::{SchemaCoverageCategory, SchemaRelationKind};
use sqlparser::ast::{CreateForeignTable, ForValues};

pub(super) fn extract_foreign_table(
    table: &CreateForeignTable,
    line: usize,
) -> Option<(SqlSchemaCreateTable, bool)> {
    let (columns, constraints, unsupported_constraints) =
        table::definitions(&table.columns, &table.constraints, line);
    Some((
        SqlSchemaCreateTable {
            table: qualified_name(&table.name)?,
            temporary: false,
            on_commit_drop: false,
            if_not_exists: table.if_not_exists,
            kind: SchemaRelationKind::ForeignTable,
            partition_default: matches!(table.for_values, Some(ForValues::Default)),
            partition_key: None,
            partition_of: table.partition_of.as_ref().and_then(qualified_name),
            inherits: table
                .inherits
                .iter()
                .flatten()
                .filter_map(qualified_name)
                .collect(),
            likes: Vec::new(),
            columns_complete: table.inherits.is_none() && table.partition_of.is_none(),
            opaque_categories: Vec::new(),
            opaque_column_reason: None,
            columns,
            constraints,
        },
        unsupported_constraints,
    ))
}

pub(super) fn record_create(
    create: Option<(SqlSchemaCreateTable, bool)>,
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<SqlSchemaEvent>,
) {
    if let Some((event, has_unsupported)) = create {
        let target = event.table.clone();
        out.push(SqlSchemaEvent::at(
            line,
            source_order.clone(),
            SqlSchemaEventKind::CreateTable(event),
        ));
        if has_unsupported {
            out.push(SqlSchemaEvent::at(
                line,
                source_order,
                SqlSchemaEventKind::Opaque {
                    target: Some(target),
                    categories: vec![
                        SchemaCoverageCategory::Constraints,
                        SchemaCoverageCategory::Indexes,
                    ],
                    reason: "unsupported table constraint is not statically modeled".to_string(),
                    table_presence: OpaqueTablePresence::None,
                },
            ));
        }
    }
}
