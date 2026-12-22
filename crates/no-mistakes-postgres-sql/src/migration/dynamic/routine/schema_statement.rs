use super::{
    location_offset, significant, source_lines, DynamicSql, ExecutionState, RoutineBody,
    TokenWithSpan,
};
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
use std::ops::Range;

pub(super) fn push_schema_statement(
    body: &RoutineBody,
    range: Range<usize>,
    ordinal: usize,
    execution: ExecutionState,
    (procedural_control, starts_in_declarations, handler_free): (bool, bool, bool),
    tokens: &[TokenWithSpan],
    result: &mut Vec<DynamicSql>,
) {
    let Range { start, end } = range;
    let Some(sql) = body.sql.get(start..end) else {
        return;
    };
    if sql.trim().is_empty() {
        return;
    }
    let source_bytes = body.source_bytes.get(start..end).unwrap_or_default();
    let source_lines = source_lines(sql, source_bytes, body.line);
    result.push(DynamicSql {
        executed: execution == ExecutionState::Definite && body.executed,
        concrete: true,
        rollbackable: false,
        direct_server_event: (!body.direct_facts_already_recovered
            && body.executed
            && !starts_in_declarations)
            .then(|| direct_server_event(body, start, tokens, execution))
            .flatten(),
        unreachable: execution == ExecutionState::Unreachable,
        stored_routine: !body.executed,
        trigger_function: body.trigger_function,
        procedural_control,
        handler_free,
        starts_in_declarations,
        query_payload: false,
        body_start: Some(start),
        call_range: None,
        clear_outer_wrapper: body.clear_outer_wrapper,
        sql: sql.to_owned(),
        line: source_lines.first().copied().unwrap_or(body.line),
        source_lines,
        source_bytes: source_bytes.to_vec(),
        anchor_offset: source_bytes.first().map_or(0, |origin| origin.offset),
        execution_origin: None,
        source_order: body
            .source_order
            .iter()
            .copied()
            .chain(std::iter::once(ordinal))
            .collect(),
    });
}

fn direct_server_event(
    body: &RoutineBody,
    start: usize,
    tokens: &[TokenWithSpan],
    execution: ExecutionState,
) -> Option<SqlSchemaEvent> {
    let code = significant(tokens);
    let head = crate::migration::statements::procedural_statement_start(&code, true)?;
    let conditional = execution == ExecutionState::Conditional;
    let kind = crate::parse::foreign_server_schema_change(&code[head..])
        .map(|change| SqlSchemaEventKind::ForeignServer {
            change,
            conditional,
        })
        .or_else(|| crate::parse::foreign_table_schema_move(&code[head..], conditional))?;
    let span = code[head].span.start;
    let offset = location_offset(&body.sql, span.line, span.column)?;
    let prefix = body.sql.get(start..offset)?;
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = prefix.rsplit('\n').next()?.chars().count() + 1;
    let mut event = SqlSchemaEvent::at(line, vec![0], kind);
    event.position_column = column;
    Some(event)
}
