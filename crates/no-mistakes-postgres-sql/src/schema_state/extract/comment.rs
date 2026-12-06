use super::{ident_parts, qualified_name};
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};
use crate::schema_state::model::SchemaCoverageCategory;
use sqlparser::ast::{
    AlterType, AlterTypeOperation, CommentObject, DropBehavior, DropDomain, DropExtension,
    DropFunction, ObjectName, ReferentialAction, Statement,
};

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

pub(super) fn record_unmodeled_ddl(
    statement: &Statement,
    line: usize,
    source_order: Vec<usize>,
    procedural_body: bool,
    out: &mut Vec<SqlSchemaEvent>,
) {
    if let Statement::AlterIndex { name, .. } = statement {
        if let Some(index_name) = qualified_name(name) {
            out.push(SqlSchemaEvent {
                line,
                source_order,
                kind: SqlSchemaEventKind::OpaqueIndex {
                    name: index_name,
                    reason: "ALTER INDEX is not statically modeled".to_string(),
                },
            });
            return;
        }
    }
    let (target, category, reason) = match statement {
        Statement::CreatePolicy(policy) => (
            qualified_name(&policy.table_name),
            SchemaCoverageCategory::Rls,
            "CREATE POLICY is not statically modeled",
        ),
        Statement::AlterPolicy(policy) => (
            qualified_name(&policy.table_name),
            SchemaCoverageCategory::Rls,
            "ALTER POLICY is not statically modeled",
        ),
        Statement::DropPolicy(policy) => (
            qualified_name(&policy.table_name),
            SchemaCoverageCategory::Rls,
            "DROP POLICY is not statically modeled",
        ),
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
        Statement::AlterType(AlterType {
            operation: AlterTypeOperation::Rename(_),
            ..
        }) => {
            out.push(SqlSchemaEvent {
                line,
                source_order,
                kind: SqlSchemaEventKind::Opaque {
                    target: None,
                    categories: vec![
                        SchemaCoverageCategory::Columns,
                        SchemaCoverageCategory::Constraints,
                        SchemaCoverageCategory::Indexes,
                    ],
                    reason: "ALTER TYPE RENAME may change dependent column and index types"
                        .to_string(),
                },
            });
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
                    out.push(SqlSchemaEvent {
                        line,
                        source_order,
                        kind: SqlSchemaEventKind::CreateTable(event),
                    });
                }
            }
            return;
        }
        _ => return,
    };
    out.push(SqlSchemaEvent {
        line,
        source_order,
        kind: SqlSchemaEventKind::Opaque {
            target,
            categories: vec![category],
            reason: reason.to_string(),
        },
    });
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
            out.push(SqlSchemaEvent {
                line,
                source_order: source_order.to_vec(),
                kind: make(qualified),
            });
        }
    }
}

pub(super) fn push_opaque(
    line: usize,
    source_order: Vec<usize>,
    reason: &str,
    out: &mut Vec<SqlSchemaEvent>,
) {
    out.push(SqlSchemaEvent {
        line,
        source_order,
        kind: SqlSchemaEventKind::Opaque {
            target: None,
            categories: SchemaCoverageCategory::ALL.to_vec(),
            reason: reason.to_string(),
        },
    });
}
