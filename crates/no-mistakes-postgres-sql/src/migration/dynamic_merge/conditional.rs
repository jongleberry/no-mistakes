use crate::migration::table_events::Positions;
use crate::schema_state::{
    SqlSchemaEvent, SqlSchemaEventKind as Kind, SqlSchemaTableMutation as Mutation,
};
use crate::types::SqlCreationNamespace;

mod scope;
mod uncertainty;
pub(in crate::migration) use uncertainty::record_uncertainty;

pub(in crate::migration) fn record_schema_events(
    statement: &sqlparser::ast::Statement,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    (line, column, ordinal): (usize, usize, usize),
    procedural_body: bool,
    scope: (&Positions, Option<SqlCreationNamespace>),
    schema_events: &mut Vec<SqlSchemaEvent>,
) {
    let (table_positions, active_path) = scope;
    let schema_order = table_positions.statement_order_at(line, column, ordinal);
    let executed = table_positions.executed(&schema_order);
    let cond = table_positions.conditional(&schema_order)
        && !matches!(statement, sqlparser::ast::Statement::Execute { .. });
    if !executed && !cond {
        return;
    }
    let start = schema_events.len();
    // Queries and DML can install types through routines. Keep any other
    // effects of the same statement, such as SELECT INTO creating a table.
    if crate::migration::definitions::opaque::calls_opaque_function(statement) {
        let mut event = SqlSchemaEvent::at(line, schema_order.clone(), Kind::OpaqueTypeInventory);
        event.position_column = column;
        schema_events.push(event);
    }
    crate::schema_state::extract::record_statement(
        statement,
        tokens,
        (line, column),
        schema_order,
        procedural_body,
        schema_events,
    );
    if !executed {
        let events = &mut schema_events[start..];
        let settled = if let [event] = events {
            table_positions
                .catalog_guard(&event.source_order)
                .is_some_and(|guard| guard.apply(statement, &mut event.kind))
        } else {
            false
        };
        if !settled {
            record_uncertainty(events);
        }
    }
    for event in &mut schema_events[start..] {
        if matches!(event.kind, Kind::DropTable { .. })
            && table_positions.drop_may_roll_back(&event.source_order)
        {
            record_uncertainty(std::slice::from_mut(event));
        }
        event.search_path = active_path.clone();
    }
}

pub(in crate::migration) fn record_possible_partition_rollback(event: &mut SqlSchemaEvent) {
    match &mut event.kind {
        Kind::ForeignServer { conditional, .. } | Kind::DropTable { conditional, .. } => {
            *conditional = true;
        }
        Kind::AlterTable {
            mutation:
                Mutation::DetachPartition { conditional, .. }
                | Mutation::AttachPartition { conditional, .. }
                | Mutation::MoveForeignTable { conditional, .. },
            ..
        } => *conditional = true,
        Kind::CreateTable(create) => create.conditional = true,
        Kind::AlterTable {
            mutation: Mutation::RenameTable { .. },
            ..
        } => {
            record_uncertainty(std::slice::from_mut(event));
        }
        _ => {}
    }
}
