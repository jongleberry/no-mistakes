use super::{qualified_name, table};
use crate::schema_state::events::{
    OpaqueTablePresence, SqlSchemaCreateTable, SqlSchemaEvent, SqlSchemaEventKind,
};
use crate::schema_state::model::harmless::UNMODELED_TABLE_CONSTRAINT;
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
            opaque_query: false,
            if_not_exists: table.if_not_exists,
            conditional: false,
            catalog_guard: None,
            kind: SchemaRelationKind::ForeignTable,
            foreign_server: Some(crate::idents::truncate_identifier(
                crate::idents::ident_key(&table.server_name),
            )),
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
            of_type: false,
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
                    reason: UNMODELED_TABLE_CONSTRAINT.to_string(),
                    table_presence: OpaqueTablePresence::None,
                    opaque_query: false,
                },
            ));
        }
    }
}

pub(super) fn extract_foreign_server(
    server: &sqlparser::ast::CreateServerStatement,
) -> Option<crate::schema_state::events::SqlSchemaForeignServerChange> {
    let name = crate::idents::truncate_identifier(qualified_name(&server.name)?.name);
    let wrapper =
        crate::idents::truncate_identifier(qualified_name(&server.foreign_data_wrapper)?.name);
    Some(
        crate::schema_state::events::SqlSchemaForeignServerChange::Create {
            name,
            wrapper,
            if_not_exists: server.if_not_exists,
        },
    )
}
