use super::super::{ident_parts, qualified_name};
use crate::idents::ident_key;
use crate::order_by_ascending;
use crate::schema::index_column_identifier;
use crate::schema_state::events::{SqlSchemaCreateIndex, SqlSchemaIndexKeyDef};
use sqlparser::ast::{CreateIndex, Expr, IndexType};

fn extract_create_index(index: &CreateIndex, only: bool) -> Option<SqlSchemaCreateIndex> {
    let table = qualified_name(&index.table_name)?;
    let keys = index
        .columns
        .iter()
        .map(|col| {
            let descending = order_by_ascending(&col.column.options) == Some(false);
            SqlSchemaIndexKeyDef {
                column: index_column_identifier(col).map(ident_key),
                expression: col.column.expr.to_string(),
                inferred_name: match crate::idents::unwrap_expr(&col.column.expr) {
                    Expr::Function(function) => ident_parts(&function.name).pop(),
                    _ => None,
                },
                opclass: col
                    .operator_class
                    .as_ref()
                    .map(|op| ident_parts(op).join(".")),
                descending,
                nulls_first: col.column.options.nulls_first.unwrap_or(descending),
            }
        })
        .collect();
    let access_method = match index.using.as_ref() {
        None | Some(IndexType::BTree) => "btree".to_string(),
        Some(IndexType::Hash) => "hash".to_string(),
        Some(other) => other.to_string().to_ascii_lowercase(),
    };
    Some(SqlSchemaCreateIndex {
        name: index.name.as_ref().and_then(qualified_name),
        table,
        unique: index.unique,
        access_method,
        keys,
        include_columns: index.include.iter().map(ident_key).collect(),
        predicate: index.predicate.as_ref().map(ToString::to_string),
        ast: Box::new(index.clone()),
        if_not_exists: index.if_not_exists,
        only,
    })
}

pub(in crate::schema_state::extract) fn record_create_index(
    index: &CreateIndex,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<crate::schema_state::SqlSchemaEvent>,
) {
    use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
    if let Some(event) =
        extract_create_index(index, crate::parse::create_index_has_only(index, tokens))
    {
        out.push(SqlSchemaEvent {
            line,
            source_order,
            kind: SqlSchemaEventKind::CreateIndex(event),
        });
    }
}
