use super::*;

pub(super) fn push_schema_statement(
    body: &RoutineBody,
    start: usize,
    end: usize,
    ordinal: usize,
    executed: bool,
    (procedural_control, starts_in_declarations): (bool, bool),
    result: &mut Vec<DynamicSql>,
) {
    let Some(sql) = body.sql.get(start..end) else {
        return;
    };
    if sql.trim().is_empty() {
        return;
    }
    let source_bytes = body.source_bytes.get(start..end).unwrap_or_default();
    let source_lines = source_lines(sql, source_bytes, body.line);
    result.push(DynamicSql {
        executed,
        rollbackable: false,
        stored_routine: !body.executed,
        trigger_function: body.trigger_function,
        procedural_control,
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
