use super::super::{ident_parts, qualified_name};
use crate::idents::{ident_key, pg_quote_ident, unwrap_expr};
use crate::order_by_ascending;
use crate::schema_state::events::{SqlSchemaCreateIndex, SqlSchemaIndexKeyDef};
use sqlparser::ast::{CreateIndex, Expr, IndexType, ObjectName};

fn format_object_name(name: &ObjectName) -> String {
    ident_parts(name)
        .into_iter()
        .map(|part| pg_quote_ident(&part))
        .collect::<Vec<_>>()
        .join(".")
}

fn extract_create_index(index: &CreateIndex, only: bool) -> Option<SqlSchemaCreateIndex> {
    let table = qualified_name(&index.table_name)?;
    let keys = index
        .columns
        .iter()
        .map(|col| {
            let descending = order_by_ascending(&col.column.options) == Some(false);
            let (base_expr, collation) = match unwrap_expr(&col.column.expr) {
                Expr::Collate { expr, collation } => {
                    (expr.as_ref(), Some(format_object_name(collation)))
                }
                _ => (&col.column.expr, None),
            };
            let column = match unwrap_expr(base_expr) {
                Expr::Identifier(ident) => Some(ident_key(ident)),
                Expr::CompoundIdentifier(parts) => parts.last().map(ident_key),
                _ => None,
            };
            SqlSchemaIndexKeyDef {
                column,
                expression: base_expr.to_string(),
                inferred_name: match unwrap_expr(base_expr) {
                    Expr::Function(function) => ident_parts(&function.name).pop(),
                    _ => None,
                },
                opclass: col.operator_class.as_ref().map(format_object_name),
                collation,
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
        bare_catalog_guard: false,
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
        out.push(SqlSchemaEvent::at(
            line,
            source_order,
            SqlSchemaEventKind::CreateIndex(event),
        ));
    }
}
