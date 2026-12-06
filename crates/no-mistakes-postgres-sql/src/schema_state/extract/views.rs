use crate::idents::ident_key;
use crate::schema_state::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};
use sqlparser::ast::{
    AlterView, AlterViewOperation, CreateView, ObjectName, ObjectType, Statement,
};

pub(in crate::schema_state) fn ident_parts(name: &ObjectName) -> Vec<String> {
    name.0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect()
}

pub(in crate::schema_state) fn qualified_name(name: &ObjectName) -> Option<SqlQualifiedName> {
    let parts = ident_parts(name);
    match parts.as_slice() {
        [name] => Some(SqlQualifiedName {
            schema: None,
            name: name.clone(),
        }),
        [.., schema, name] => Some(SqlQualifiedName {
            schema: Some(schema.clone()),
            name: name.clone(),
        }),
        [] => None,
    }
}

pub(super) fn record_view_stmt(
    statement: &Statement,
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
) -> bool {
    match statement {
        Statement::CreateView(v) => record_create_view(v, line, source_order.to_vec(), out),
        Statement::AlterView(a) => record_alter_view(a, line, source_order.to_vec(), out),
        Statement::Drop {
            object_type: ObjectType::View | ObjectType::MaterializedView,
            names,
            ..
        } => super::comment::push_drops(names, line, source_order, out, |name| {
            SqlSchemaEventKind::DropView { name }
        }),
        _ => return false,
    }
    true
}

fn record_create_view(
    view: &CreateView,
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<SqlSchemaEvent>,
) {
    if let Some(name) = qualified_name(&view.name) {
        out.push(SqlSchemaEvent {
            line,
            source_order,
            kind: SqlSchemaEventKind::CreateView {
                name,
                temporary: view.temporary,
                if_not_exists: view.if_not_exists,
            },
        });
    }
}

fn record_alter_view(
    alter: &AlterView,
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<SqlSchemaEvent>,
) {
    let Some(name) = qualified_name(&alter.name) else {
        return;
    };
    let (new_name, rename_only) = match &alter.operation {
        AlterViewOperation::RenameTo { new_name } => match qualified_name(new_name) {
            Some(target) => (target, true),
            None => return,
        },
        AlterViewOperation::SetSchema { schema_name } => match ident_parts(schema_name).pop() {
            Some(schema) => (
                SqlQualifiedName {
                    schema: Some(schema),
                    name: name.name.clone(),
                },
                false,
            ),
            None => return,
        },
        _ => return,
    };
    out.push(SqlSchemaEvent {
        line,
        source_order,
        kind: SqlSchemaEventKind::AlterView {
            name,
            new_name,
            rename_only,
        },
    });
}

pub(super) fn record_sequence_owner(
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
) -> bool {
    if let Some((name, if_exists, owner)) = crate::parse::sequence_owner(tokens) {
        if let Some(name) = qualified_name(&name) {
            out.push(SqlSchemaEvent {
                line,
                source_order: source_order.to_vec(),
                kind: SqlSchemaEventKind::AlterSequenceOwner {
                    name,
                    if_exists,
                    owner: owner.as_ref().map(ident_parts),
                },
            });
        }
        return true;
    }
    false
}
