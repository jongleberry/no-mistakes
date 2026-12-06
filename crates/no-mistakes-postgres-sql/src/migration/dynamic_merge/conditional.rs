use crate::schema_state::{
    SchemaCoverageCategory as Cat, SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaEvent,
    SqlSchemaEventKind as Kind,
};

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
                let (target, categories) = conditional_scope(kind);
                event.kind = Kind::Opaque {
                    target: target.cloned(),
                    categories,
                    reason: "conditional schema statement may execute".to_string(),
                };
            }
        }
    }
}

fn make_named_mutation_conditional(event: &Auxiliary) -> Option<Auxiliary> {
    let conditional = match event {
        Auxiliary::ConditionalEnumMutation { .. }
        | Auxiliary::ConditionalRoutineMutation { .. } => event.clone(),
        Auxiliary::AddEnumValue { name, .. } | Auxiliary::RenameEnumValue { name, .. } => {
            Auxiliary::ConditionalEnumMutation {
                name: name.clone(),
                may_drop: false,
                cascade: false,
            }
        }
        Auxiliary::DropType { name, cascade, .. } => Auxiliary::ConditionalEnumMutation {
            name: name.clone(),
            may_drop: true,
            cascade: *cascade,
        },
        Auxiliary::DropFunction {
            target, cascade, ..
        } => Auxiliary::ConditionalRoutineMutation {
            target: target.clone(),
            replace: false,
            cascade: *cascade,
        },
        Auxiliary::CreateFunction(create) if create.replace => {
            Auxiliary::ConditionalRoutineMutation {
                target: create.target.clone(),
                replace: true,
                cascade: false,
            }
        }
        _ => return None,
    };
    Some(conditional)
}

fn conditional_scope(kind: &Kind) -> (Option<&crate::schema_state::SqlQualifiedName>, Vec<Cat>) {
    match kind {
        Kind::Auxiliary(event) => (event.relation(), event.affected_categories()),
        Kind::AddColumnIdentity { table, .. } => (
            Some(table),
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
        ),
        Kind::CommentTable { table, .. } | Kind::CommentColumn { table, .. } => {
            (Some(table), vec![Cat::Columns])
        }
        Kind::DropTable {
            table,
            cascade: false,
            ..
        } => (Some(table), Cat::ALL.to_vec()),
        Kind::CreateIndex(index) => (Some(&index.table), vec![Cat::Indexes]),
        _ => (None, Cat::ALL.to_vec()),
    }
}

fn conditional_table_change(
    table: &crate::schema_state::SqlQualifiedName,
    if_exists: bool,
    only: bool,
) -> Kind {
    Kind::OpaqueAlter {
        table: table.clone(),
        if_exists,
        only,
        categories: vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
        reason: "conditional schema statement may execute".to_string(),
        partition: None,
        invalidate_incoming_foreign_keys: false,
    }
}
