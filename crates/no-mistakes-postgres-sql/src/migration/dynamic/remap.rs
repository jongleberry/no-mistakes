use crate::schema_state::{SqlSchemaConstraintDef, SqlSchemaEventKind};
use crate::types::SqlSchemaFileFacts;

pub(in super::super) fn position_for_origin(sql: &str, origin: super::Origin) -> (usize, usize) {
    let prefix = &sql[..origin.offset.min(sql.len())];
    let line_start = prefix.rfind('\n').map_or(0, |at| at + 1);
    (origin.line, prefix[line_start..].chars().count() + 1)
}

pub(in super::super) fn location_offset(sql: &str, line: u64, column: u64) -> Option<usize> {
    let line_start = sql
        .split_inclusive('\n')
        .take(line.saturating_sub(1) as usize)
        .map(str::len)
        .sum::<usize>();
    let current_line = sql.get(line_start..)?.split('\n').next()?;
    let column_offset = if column <= 1 {
        0
    } else {
        current_line
            .char_indices()
            .nth(column.saturating_sub(1) as usize)
            .map_or(current_line.len(), |(offset, _)| offset)
    };
    Some(line_start + column_offset)
}

pub(in super::super) fn remap_search_path_positions(
    facts: &mut SqlSchemaFileFacts,
    dynamic: &super::DynamicSql,
    outer_pos: (usize, usize),
    exec_pos: (usize, usize),
    keep_search_path: bool,
) {
    if let Some(ddl) = &mut facts.ddl_projection {
        remap_search_path_positions(ddl, dynamic, outer_pos, exec_pos, keep_search_path);
    }
    for event in &mut facts.table_events {
        if dynamic.execution_origin.is_some() {
            event.set_execution_position(exec_pos);
        } else if event.line() == outer_pos.0 {
            let column = outer_pos.1 + event.position().1.saturating_sub(1);
            *event.position_column_mut() = column;
        }
    }
    for (event, _) in &mut facts.rolled_back_table_events {
        if dynamic.execution_origin.is_some() {
            event.set_execution_position(exec_pos);
        } else if event.line() == outer_pos.0 {
            let column = outer_pos.1 + event.position().1.saturating_sub(1);
            *event.position_column_mut() = column;
        }
    }
    for event in facts
        .schema_events
        .iter_mut()
        .chain(facts.rolled_back_renames.iter_mut().map(|(e, _)| e))
    {
        if dynamic.execution_origin.is_some() {
            event.execution_position = Some(exec_pos);
        } else if event.line == outer_pos.0 {
            event.position_column = outer_pos.1 + event.position().1.saturating_sub(1);
        }
    }
    let existing = std::mem::take(&mut facts.search_path_changes);
    if keep_search_path {
        for ((line, column), namespace) in existing {
            let key = if dynamic.execution_origin.is_some() {
                exec_pos
            } else {
                let mapped_line = dynamic.source_line(line);
                let mapped_col = if mapped_line == outer_pos.0 {
                    outer_pos.1 + column.saturating_sub(1)
                } else {
                    column
                };
                (mapped_line, mapped_col)
            };
            facts.search_path_changes.insert(key, namespace);
        }
    }
}

pub(in super::super) fn remap_fact_lines(
    facts: &mut SqlSchemaFileFacts,
    dynamic: &super::DynamicSql,
) {
    if let Some(ddl) = &mut facts.ddl_projection {
        remap_fact_lines(ddl, dynamic);
    }
    for statement in &mut facts.unanalyzable_statements {
        let mut order = dynamic.source_order.clone();
        order.extend(&statement.source_order);
        statement.source_order = order;
        statement.line = dynamic.source_line(statement.line);
    }
    for event in &mut facts.table_events {
        let mut order = dynamic.source_order.clone();
        order.extend(event.source_order());
        *event.source_order_mut() = order;
        *event.line_mut() = dynamic.source_line(event.line());
    }
    for (event, _) in &mut facts.rolled_back_table_events {
        let mut order = dynamic.source_order.clone();
        order.extend(event.source_order());
        *event.source_order_mut() = order;
        *event.line_mut() = dynamic.source_line(event.line());
    }
    for event in facts
        .schema_events
        .iter_mut()
        .chain(facts.rolled_back_renames.iter_mut().map(|(e, _)| e))
    {
        let mut order = dynamic.source_order.clone();
        order.extend(&event.source_order);
        event.source_order = order;
        event.line = dynamic.source_line(event.line);
        remap_schema_definition_lines(&mut event.kind, dynamic);
    }
    for index in &mut facts.indexes {
        index.line = dynamic.source_line(index.line);
    }
    for index in &mut facts.dropped_indexes {
        index.line = dynamic.source_line(index.line);
    }
    for table in &mut facts.dropped_tables {
        table.line = dynamic.source_line(table.line);
    }
    for key in &mut facts.foreign_keys {
        // Keep the same nested statement path as the corresponding schema event.
        if let Some((order, _)) = &mut key.conditional_addition {
            order.splice(..0, dynamic.source_order.iter().copied());
        }
        key.line = dynamic.source_line(key.line);
        key.table_line = key.table_line.map(|line| dynamic.source_line(line));
        key.replay_line = dynamic.source_line(key.replay_line);
    }
    for column in &mut facts.add_columns {
        column.line = dynamic.source_line(column.line);
    }
    for constraint in &mut facts.unnamed_constraints {
        constraint.line = dynamic.source_line(constraint.line);
    }
    for setting in &mut facts.setting_uses {
        setting.line = dynamic.source_line(setting.line);
    }
    for clause in &mut facts.clause_uses {
        clause.line = dynamic.source_line(clause.line);
        clause.column = 1;
    }
    for call in &mut facts.function_calls {
        call.line = dynamic.source_line(call.line);
        call.in_stored_routine |= dynamic.stored_routine;
    }
    for statement in &mut facts.statement_kinds {
        statement.line = dynamic.source_line(statement.line);
    }
    for constraint in &mut facts.not_valid_constraints {
        constraint.line = dynamic.source_line(constraint.line);
    }
    for constraint in &mut facts.validated_constraints {
        constraint.line = dynamic.source_line(constraint.line);
    }
    for identifier in &mut facts.declared_identifiers {
        identifier.line = dynamic.source_line(identifier.line);
    }
}

fn remap_schema_definition_lines(kind: &mut SqlSchemaEventKind, dynamic: &super::DynamicSql) {
    use SqlSchemaEventKind::{AddColumn, AddConstraint, CreateTable};
    let constraints = match kind {
        CreateTable(table) => {
            for column in &mut table.columns {
                column.line = dynamic.source_line(column.line);
            }
            table.constraints.as_mut_slice()
        }
        AddColumn {
            column,
            constraints,
            ..
        } => {
            column.line = dynamic.source_line(column.line);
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
        *line = dynamic.source_line(*line);
    }
}
