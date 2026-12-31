use super::SqlSchemaFileFacts;
use crate::schema_state::{SqlSchemaConstraintDef, SqlSchemaEventKind};

impl SqlSchemaFileFacts {
    /// Preserve SQL execution order while reporting generated statements at their declarations.
    pub fn map_migration_lines(&mut self, lines: &[usize]) {
        map_lines(
            self,
            &|line| lines.get(line.saturating_sub(1)).copied().unwrap_or(line),
            &[],
            false,
            true,
        );
    }
}

pub(in super::super::super) fn remap_fact_lines(
    facts: &mut SqlSchemaFileFacts,
    dynamic: &super::super::DynamicSql,
) {
    map_lines(
        facts,
        &|line| dynamic.source_line(line),
        &dynamic.source_order,
        dynamic.stored_routine,
        false,
    );
}

fn map_lines(
    facts: &mut SqlSchemaFileFacts,
    source_line: &dyn Fn(usize) -> usize,
    prefix: &[usize],
    stored_routine: bool,
    generated: bool,
) {
    if let Some(ddl) = &mut facts.ddl_projection {
        map_lines(ddl, source_line, prefix, stored_routine, generated);
    }
    for statement in &mut facts.unanalyzable_statements {
        statement.source_order.splice(..0, prefix.iter().copied());
        statement.line = source_line(statement.line);
    }
    for event in facts.table_events.iter_mut().chain(
        facts
            .rolled_back_table_events
            .iter_mut()
            .map(|(event, _)| event),
    ) {
        event.source_order_mut().splice(..0, prefix.iter().copied());
        if generated {
            event.set_execution_position(event.execution_position());
        }
        *event.line_mut() = source_line(event.line());
    }
    for event in facts
        .schema_events
        .iter_mut()
        .chain(facts.rolled_back_renames.iter_mut().map(|(e, _)| e))
    {
        event.source_order.splice(..0, prefix.iter().copied());
        if generated {
            event
                .execution_position
                .get_or_insert((event.line, event.position_column));
        }
        event.line = source_line(event.line);
        remap_schema_definition_lines(&mut event.kind, source_line);
    }
    for index in &mut facts.indexes {
        index.line = source_line(index.line);
    }
    for index in &mut facts.dropped_indexes {
        index.line = source_line(index.line);
    }
    for table in &mut facts.dropped_tables {
        table.line = source_line(table.line);
    }
    for key in &mut facts.foreign_keys {
        // Keep the same nested statement path as the corresponding schema event.
        if let Some((order, _)) = &mut key.conditional_addition {
            order.splice(..0, prefix.iter().copied());
        }
        key.line = source_line(key.line);
        key.table_line = key.table_line.map(|line| source_line(line));
        key.replay_line = source_line(key.replay_line);
    }
    for column in &mut facts.add_columns {
        column.line = source_line(column.line);
    }
    for constraint in &mut facts.unnamed_constraints {
        constraint.line = source_line(constraint.line);
    }
    for setting in &mut facts.setting_uses {
        setting.line = source_line(setting.line);
    }
    for clause in &mut facts.clause_uses {
        clause.line = source_line(clause.line);
        clause.column = 1;
    }
    for call in &mut facts.function_calls {
        call.line = source_line(call.line);
        call.in_stored_routine |= stored_routine;
    }
    for statement in &mut facts.statement_kinds {
        statement.line = source_line(statement.line);
    }
    for constraint in &mut facts.not_valid_constraints {
        constraint.line = source_line(constraint.line);
    }
    for constraint in &mut facts.validated_constraints {
        constraint.line = source_line(constraint.line);
    }
    for identifier in &mut facts.declared_identifiers {
        identifier.line = source_line(identifier.line);
    }
}

fn remap_schema_definition_lines(
    kind: &mut SqlSchemaEventKind,
    source_line: &dyn Fn(usize) -> usize,
) {
    use SqlSchemaEventKind::{AddColumn, AddConstraint, CreateTable};
    let constraints = match kind {
        CreateTable(table) => {
            for column in &mut table.columns {
                column.line = source_line(column.line);
            }
            table.constraints.as_mut_slice()
        }
        AddColumn {
            column,
            constraints,
            ..
        } => {
            column.line = source_line(column.line);
            constraints.as_mut_slice()
        }
        AddConstraint { constraint, .. } => std::slice::from_mut(constraint),
        _ => return,
    };
    for constraint in constraints {
        let line = match constraint {
            SqlSchemaConstraintDef::PrimaryKey { line, .. }
            | SqlSchemaConstraintDef::Unique { line, .. }
            | SqlSchemaConstraintDef::ForeignKey { line, .. }
            | SqlSchemaConstraintDef::Check { line, .. } => line,
        };
        *line = source_line(*line);
    }
}
