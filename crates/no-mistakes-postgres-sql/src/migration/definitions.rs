use crate::idents::{ident_key, is_temporary_schema, truncate_identifier};
use crate::types::{SqlMigrationDefinition, SqlMigrationDefinitionEvent as Event};
use sqlparser::ast::{
    AlterTypeOperation, AlterViewOperation, CreateFunction, DropBehavior, DropFunction, ObjectName,
    OnCommit, Statement,
};

mod alter_table;
mod barriers;
mod drops;
pub(super) mod opaque;
mod session;
mod signature;
pub(super) mod type_inventory;
pub(super) use barriers::Barriers;
use signature::function_identity;
pub(crate) use signature::pg_catalog_type_alias;

pub(super) fn record(statement: &Statement, line: usize, ordinal: usize, out: &mut Vec<Event>) {
    if session::record(statement, out) {
        return;
    }
    if opaque::calls_opaque_function(statement) {
        out.push(Event::OpaqueExecution {
            line,
            can_end_transaction: false,
        });
        return;
    }
    match statement {
        Statement::CreateIndex(index) => {
            let Some([schema, table]) = qualified_name(&index.table_name) else {
                return;
            };
            if is_temporary_schema(&schema) {
                return;
            }
            if let Some([name]) = index.name.as_ref().and_then(identifier_parts) {
                out.push(Event::Create {
                    definition: SqlMigrationDefinition {
                        name: vec![schema.clone(), name],
                        argument_types: None,
                    },
                    unqualified_index_table: (index.table_name.0.len() == 1).then(|| table.clone()),
                    index_owner: Some(alter_table::index_owner(index, [schema, table], ordinal)),
                    line,
                });
            }
        }
        Statement::AlterTable(alter) => alter_table::record(alter, out),
        Statement::CreateTable(table) => {
            if let Some([schema, name]) = qualified_name(&table.name) {
                if table.temporary || is_temporary_schema(&schema) {
                    out.push(Event::TemporaryTable {
                        name,
                        on_commit_drop: table.on_commit == Some(OnCommit::Drop),
                    });
                } else {
                    alter_table::record_parents(table, [schema, name], out);
                }
            }
        }
        Statement::CreateFunction(function) if !function.temporary => {
            record_create_function(function, line, out);
        }
        Statement::DropFunction(drop) => record_drop_function(drop, out),
        Statement::Drop { .. }
        | Statement::DropExtension(_)
        | Statement::DropDomain(_)
        | Statement::DropOperator(_)
        | Statement::DropOperatorClass(_)
        | Statement::DropOperatorFamily(_) => drops::record(statement, out),
        Statement::AlterFunction(_) => out.push(Event::ResetFunctions),
        Statement::AlterIndex { .. } => out.push(Event::ResetIndexes),
        Statement::AlterType(alter) if matches!(alter.operation, AlterTypeOperation::Rename(_)) => {
            out.push(Event::ResetDefinitions);
        }
        Statement::AlterView(alter)
            if matches!(
                alter.operation,
                AlterViewOperation::RenameTo { .. } | AlterViewOperation::SetSchema { .. }
            ) =>
        {
            out.push(Event::ResetDefinitions);
        }
        Statement::AlterSchema(_) => out.push(Event::Reset),
        Statement::Execute { .. } => out.push(Event::OpaqueExecution {
            line,
            can_end_transaction: false,
        }),
        Statement::Call(_) => out.push(Event::OpaqueExecution {
            line,
            can_end_transaction: true,
        }),
        _ => {}
    }
}

fn record_create_function(function: &CreateFunction, line: usize, out: &mut Vec<Event>) {
    let Some(definition) =
        function_identity(&function.name, function.args.as_deref().unwrap_or(&[]))
    else {
        return;
    };
    if !is_temporary_schema(&definition.name[0]) {
        out.push(Event::Create {
            definition,
            unqualified_index_table: None,
            index_owner: None,
            line,
        });
    }
}

fn record_drop_function(drop: &DropFunction, out: &mut Vec<Event>) {
    if drop.drop_behavior == Some(DropBehavior::Cascade) {
        out.push(Event::Reset);
        return;
    }
    for function in &drop.func_desc {
        if qualified_name(&function.name).is_some_and(|[schema, _]| is_temporary_schema(&schema)) {
            continue;
        }
        match &function.args {
            Some(args) => {
                out.push(function_identity(&function.name, args).map_or(Event::Reset, Event::Drop));
            }
            None => out.push(
                qualified_name(&function.name)
                    .map_or(Event::Reset, |name| Event::DropFunction(name.into())),
            ),
        }
    }
}

/// The name PostgreSQL stores: folded, then cut to 63 bytes.
fn stored_key(ident: &sqlparser::ast::Ident) -> String {
    truncate_identifier(ident_key(ident))
}

fn identifier_parts<const N: usize>(name: &ObjectName) -> Option<[String; N]> {
    name.0
        .iter()
        .map(|part| part.as_ident().map(stored_key))
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()
}

fn qualified_name(name: &ObjectName) -> Option<[String; 2]> {
    match name.0.len() {
        1 => identifier_parts(name).map(|[name]| ["public".into(), name]),
        2 => identifier_parts(name),
        _ => None,
    }
}

#[cfg(test)]
mod opaque_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod type_inventory_tests;
