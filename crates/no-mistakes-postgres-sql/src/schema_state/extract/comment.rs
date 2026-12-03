use super::{ident_parts, qualified_name};
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};
use sqlparser::ast::{CommentObject, ObjectName};

pub(super) fn record_comment(
    object_type: CommentObject,
    object_name: &ObjectName,
    comment: Option<&str>,
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<SqlSchemaEvent>,
) {
    let comment = comment.map(str::to_owned);
    match object_type {
        CommentObject::Table => {
            if let Some(table) = qualified_name(object_name) {
                out.push(SqlSchemaEvent {
                    line,
                    source_order,
                    kind: SqlSchemaEventKind::CommentTable { table, comment },
                });
            }
        }
        CommentObject::Column => {
            let parts = ident_parts(object_name);
            let (schema, table, column) = match parts.as_slice() {
                [table, column] => (None, table.clone(), column.clone()),
                [schema, table, column] => (Some(schema.clone()), table.clone(), column.clone()),
                _ => return,
            };
            out.push(SqlSchemaEvent {
                line,
                source_order,
                kind: SqlSchemaEventKind::CommentColumn {
                    table: SqlQualifiedName {
                        schema,
                        name: table,
                    },
                    column,
                    comment,
                },
            });
        }
        _ => {}
    }
}
