use super::{ident_parts, qualified_name};
use crate::schema_state::events::{
    OpaqueTablePresence, SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind,
};
use crate::schema_state::model::SchemaCoverageCategory;
use sqlparser::ast::{
    AlterType, AlterTypeOperation, CommentObject, DropBehavior, DropDomain, DropExtension,
    DropFunction, ObjectName, ReferentialAction, Statement,
};

mod opaque;
pub(in crate::schema_state::extract) use opaque::{push_opaque, push_schema_opaque};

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
                out.push(SqlSchemaEvent::at(
                    line,
                    source_order,
                    SqlSchemaEventKind::CommentTable { table, comment },
                ));
            }
        }
        CommentObject::Column => {
            let parts = ident_parts(object_name);
            let (schema, table, column) = match parts.as_slice() {
                [table, column] => (None, table.clone(), column.clone()),
                [schema, table, column] => (Some(schema.clone()), table.clone(), column.clone()),
                _ => return,
            };
            out.push(SqlSchemaEvent::at(
                line,
                source_order,
                SqlSchemaEventKind::CommentColumn {
                    table: SqlQualifiedName {
                        schema,
                        name: table,
                    },
                    column,
                    comment,
                },
            ));
        }
        _ => {}
    }
}

pub(super) fn record_unmodeled_ddl(
    statement: &Statement,
    line: usize,
    source_order: Vec<usize>,
    procedural_body: bool,
    out: &mut Vec<SqlSchemaEvent>,
) {
    let (target, category, reason) = match statement {
        Statement::CreateTrigger(trigger) => (
            qualified_name(&trigger.table_name),
            SchemaCoverageCategory::Triggers,
            "CREATE TRIGGER is not statically modeled",
        ),
        Statement::DropTrigger(drop) => (
            drop.table_name.as_ref().and_then(qualified_name),
            SchemaCoverageCategory::Triggers,
            "DROP TRIGGER is not statically modeled",
        ),
        Statement::CreateForeignTable(table) if table.partition_of.is_some() => (
            table.partition_of.as_ref().and_then(qualified_name),
            SchemaCoverageCategory::Partitions,
            "CREATE FOREIGN TABLE PARTITION OF is not statically modeled",
        ),
        Statement::AlterType(AlterType {
            operation: AlterTypeOperation::Rename(_),
            ..
        }) => {
            out.push(SqlSchemaEvent::at(
                line,
                source_order,
                SqlSchemaEventKind::Opaque {
                    target: None,
                    categories: vec![
                        SchemaCoverageCategory::Columns,
                        SchemaCoverageCategory::Constraints,
                        SchemaCoverageCategory::Indexes,
                    ],
                    reason: "ALTER TYPE RENAME may change dependent column and index types"
                        .to_string(),
                    table_presence: OpaqueTablePresence::None,
                },
            ));
            return;
        }
        Statement::DropDomain(DropDomain {
            drop_behavior: Some(DropBehavior::Cascade),
            ..
        })
        | Statement::DropExtension(DropExtension {
            cascade_or_restrict: Some(ReferentialAction::Cascade),
            ..
        })
        | Statement::DropFunction(DropFunction {
            drop_behavior: Some(DropBehavior::Cascade),
            ..
        }) => {
            push_opaque(
                line,
                source_order,
                "cascading domain, extension, or routine drop has schema-wide effects",
                OpaqueTablePresence::None,
                out,
            );
            return;
        }
        Statement::Query(query) if !procedural_body => {
            if let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() {
                if let Some(event) = select
                    .into
                    .as_ref()
                    .and_then(super::table::extract_select_into)
                {
                    out.push(SqlSchemaEvent::at(
                        line,
                        source_order,
                        SqlSchemaEventKind::CreateTable(event),
                    ));
                }
            }
            return;
        }
        _ => return,
    };
    out.push(SqlSchemaEvent::at(
        line,
        source_order,
        SqlSchemaEventKind::Opaque {
            target,
            categories: vec![category],
            reason: reason.to_string(),
            table_presence: OpaqueTablePresence::None,
        },
    ));
}

pub(super) fn push_drops(
    names: &[ObjectName],
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
    make: impl Fn(SqlQualifiedName) -> SqlSchemaEventKind,
) {
    for name in names {
        if let Some(qualified) = qualified_name(name) {
            out.push(SqlSchemaEvent::at(
                line,
                source_order.to_vec(),
                make(qualified),
            ));
        }
    }
}
