//! Positions for text that is inserted into SQL but not written there.
//!
//! A line of SQL normally maps to the source line after the one before it. A
//! newline that arrives inside a constant has no source line of its own, so
//! every line of the inserted text is tied to the line that inserts it.

use super::EmbeddedSqlSourcePosition;
use std::path::Path;

/// One position per SQL line of `sql`, all on `line`.
pub(in crate::embedded) fn pinned(
    sql: &str,
    line: u32,
    path: Option<&Path>,
) -> Vec<EmbeddedSqlSourcePosition> {
    (1..=super::newlines(sql) + 1)
        .map(|sql_line| entry(sql_line, line, path))
        .collect()
}

/// Pins `sql` to `line` when it has several lines and nothing mapped them.
/// One line of text needs no position: it is already on its fragment's line.
pub(in crate::embedded) fn pin_unmapped(
    positions: &mut Vec<EmbeddedSqlSourcePosition>,
    sql: &str,
    line: u32,
) {
    if positions.is_empty() && sql.contains('\n') {
        *positions = pinned(sql, line, None);
    }
}

fn entry(sql_line: u32, source_line: u32, path: Option<&Path>) -> EmbeddedSqlSourcePosition {
    EmbeddedSqlSourcePosition {
        sql_line,
        sql_column: 1,
        source_line,
        source_path: path.map(Path::to_path_buf),
        inserted_line: None,
    }
}

/// Where a marker of `width` characters at `at` was replaced by `text`.
///
/// Positions after the marker move with the SQL, and each inserted line stays
/// on the source line the marker was on.
pub(in crate::embedded) fn replace(
    positions: &mut Vec<EmbeddedSqlSourcePosition>,
    first_line: u32,
    at: (u32, u32),
    width: u32,
    text: &str,
) {
    let added = super::newlines(text);
    let last = text.rsplit('\n').next().unwrap_or_default().chars().count() as u32;
    // The column just after the inserted text.
    let end = if added == 0 { at.1 + last } else { last + 1 };
    let split = positions.partition_point(|p| (p.sql_line, p.sql_column) <= at);
    let governing = split.checked_sub(1).map(|index| &positions[index]);
    let line = governing.map_or(first_line + at.0 - 1, |position| {
        position.source_line + at.0 - position.sql_line
    });
    let path = governing.and_then(|position| position.source_path.clone());
    let inserted_line = governing.and_then(|position| position.inserted_line);
    for position in &mut positions[split..] {
        if position.sql_line == at.0 {
            position.sql_column = end + position.sql_column.saturating_sub(at.1 + width);
        }
        position.sql_line += added;
    }
    positions.splice(
        split..split,
        (1..=added).map(|offset| EmbeddedSqlSourcePosition {
            inserted_line,
            ..entry(at.0 + offset, line, path.as_deref())
        }),
    );
}
