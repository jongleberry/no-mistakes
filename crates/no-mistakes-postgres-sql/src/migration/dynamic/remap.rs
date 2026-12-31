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

mod lines;
pub(in super::super) use lines::remap_fact_lines;
