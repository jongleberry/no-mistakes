mod scope;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaEvent,
    SqlSchemaEventKind as Kind,
};
use scope::{conditional_scope, conditional_table_change, make_named_mutation_conditional};

pub(in crate::migration) fn record_schema_events(
    statement: &sqlparser::ast::Statement,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    (line, column): (usize, usize),
    ordinal: usize,
    procedural_body: bool,
    table_positions: &crate::migration::table_events::Positions,
    schema_events: &mut Vec<SqlSchemaEvent>,
) {
    let schema_order = table_positions.statement_order_at(line, column, ordinal);
    let executed = table_positions.executed(&schema_order);
    if !(executed
        || (table_positions.conditional(&schema_order)
            && !matches!(statement, sqlparser::ast::Statement::Execute { .. })))
    {
        return;
    }
    let start = schema_events.len();
    crate::schema_state::extract::record_statement(
        statement,
        tokens,
        line,
        schema_order,
        procedural_body,
        schema_events,
    );
    if !executed {
        record_uncertainty(&mut schema_events[start..]);
    }
}

pub(in crate::migration) fn record_uncertainty(events: &mut [SqlSchemaEvent]) {
    for event in events {
        match &mut event.kind {
            Kind::Opaque { .. }
            | Kind::OpaqueAlter { .. }
            | Kind::OpaqueIndex { .. }
            | Kind::UnknownSearchPath { .. } => {}
            Kind::SearchPath { local, .. } => {
                event.kind = Kind::UnknownSearchPath {
                    local: Some(*local),
                };
            }
            Kind::AlterTable {
                table,
                if_exists,
                only,
                mutation,
            } => {
                event.kind = Kind::OpaqueAlter {
                    table: table.clone(),
                    if_exists: *if_exists,
                    only: *only,
                    categories: mutation.affected_categories(),
                    reason: "conditional ALTER TABLE statement may execute".to_string(),
                    partition: mutation.other_relation().cloned(),
                    invalidate_incoming_foreign_keys: mutation.may_change_incoming_foreign_keys(),
                    rename_target: match mutation {
                        crate::schema_state::SqlSchemaTableMutation::RenameTable { new } => {
                            Some(new.clone())
                        }
                        _ => None,
                    },
                };
            }
            Kind::AddColumn {
                table,
                table_if_exists,
                only,
                ..
            }
            | Kind::AddConstraint {
                table,
                table_if_exists,
                only,
                ..
            } => {
                event.kind = conditional_table_change(table, *table_if_exists, *only);
            }
            Kind::SetColumnDefault { table, only, .. } => {
                event.kind = Kind::OpaqueAlter {
                    table: table.clone(),
                    if_exists: false,
                    only: *only,
                    categories: vec![Cat::Columns],
                    reason: "conditional ALTER TABLE statement may execute".to_string(),
                    partition: None,
                    invalidate_incoming_foreign_keys: false,
                    rename_target: None,
                };
            }
            Kind::SetColumnNotNull { table, only, .. }
            | Kind::ValidateConstraint { table, only, .. } => {
                event.kind = conditional_table_change(table, false, *only);
            }
            Kind::RenameIndex(index) => {
                let mut index = index.clone();
                index.conditional = true;
                event.kind = Kind::RenameIndex(index);
            }
            Kind::AttachIndex(index) => {
                let mut index = index.clone();
                index.conditional = true;
                event.kind = Kind::AttachIndex(index);
            }
            kind => {
                if let Kind::Auxiliary(auxiliary) = kind {
                    if let Auxiliary::RenameView { conditional, .. }
                    | Auxiliary::SetViewSchema { conditional, .. }
                    | Auxiliary::DropView { conditional, .. }
                    | Auxiliary::RenameFunction { conditional, .. } = auxiliary.as_mut()
                    {
                        *conditional = true;
                        continue;
                    }
                    if let Auxiliary::CreateView(view) = auxiliary.as_mut() {
                        view.conditional = true;
                        continue;
                    }
                    if let Some(conditional) = make_named_mutation_conditional(auxiliary) {
                        event.kind = Kind::Auxiliary(Box::new(conditional));
                        continue;
                    }
                }
                let (target, categories, table_presence) = conditional_scope(kind);
                event.kind = Kind::Opaque {
                    target: target.cloned(),
                    categories,
                    reason: "conditional schema statement may execute".to_string(),
                    table_presence,
                };
            }
        }
    }
}
