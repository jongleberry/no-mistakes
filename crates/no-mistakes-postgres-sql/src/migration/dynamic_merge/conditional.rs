use crate::migration::table_events::Positions;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaEvent,
    SqlSchemaEventKind as Kind, SqlSchemaTableMutation as Mutation,
};
use crate::types::SqlCreationNamespace;

mod scope;
use scope::{
    conditional_add_column, conditional_scope, conditional_table_change,
    make_named_mutation_conditional,
};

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

pub(in crate::migration) fn record_uncertainty(events: &mut [SqlSchemaEvent]) {
    let cats = || vec![Cat::Columns, Cat::Constraints, Cat::Indexes];
    for event in events {
        match &mut event.kind {
            Kind::Opaque { .. }
            | Kind::OpaqueAlter { .. }
            | Kind::OpaqueIndex { .. }
            | Kind::ConditionalDropIndex(_)
            | Kind::UnknownSearchPath { .. } => {}
            Kind::CreateSchema { conditional, .. } => *conditional = true,
            Kind::DiscardTemp { conditional }
            | Kind::ForeignServer { conditional, .. }
            | Kind::DropTable {
                foreign: true,
                conditional,
                ..
            } => {
                *conditional = true;
            }
            Kind::DropIndex {
                name,
                cascade: false,
                ..
            } => {
                event.kind = Kind::ConditionalDropIndex(name.clone());
            }
            Kind::SearchPath { local, .. } => {
                event.kind = Kind::UnknownSearchPath {
                    local: Some(*local),
                };
            }
            Kind::AlterTable {
                mutation:
                    Mutation::DetachPartition { conditional, .. }
                    | Mutation::AttachPartition { conditional, .. }
                    | Mutation::MoveForeignTable { conditional, .. },
                ..
            } => *conditional = true,
            Kind::CreateTable(create) if create.partition_of.is_some() => create.conditional = true,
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
                    attaches_partition: matches!(
                        mutation,
                        crate::schema_state::SqlSchemaTableMutation::AttachPartition { .. }
                    ),
                    invalidate_incoming_foreign_keys: mutation.may_change_incoming_foreign_keys(),
                    rename_target: match mutation {
                        crate::schema_state::SqlSchemaTableMutation::RenameTable { new } => {
                            Some(new.clone())
                        }
                        _ => None,
                    },
                    preserves_namespace: false,
                };
            }
            Kind::AddColumn {
                table,
                table_if_exists,
                only,
                column,
                constraints,
                ..
            } => {
                event.kind =
                    conditional_add_column(table, *table_if_exists, *only, column, constraints)
            }
            Kind::AddConstraint {
                table,
                table_if_exists,
                only,
                constraint,
                ..
            } => {
                event.kind = conditional_table_change(
                    table,
                    *table_if_exists,
                    *only,
                    constraint.affected_categories(),
                    false,
                );
            }
            Kind::SetColumnDefault { table, only, .. } => {
                event.kind =
                    conditional_table_change(table, false, *only, vec![Cat::Columns], false);
            }
            Kind::SetColumnNotNull { table, only, .. } => {
                event.kind = conditional_table_change(table, false, *only, cats(), false);
            }
            Kind::ValidateConstraint { table, only, .. } => {
                event.kind =
                    conditional_table_change(table, false, *only, vec![Cat::Constraints], false);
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
