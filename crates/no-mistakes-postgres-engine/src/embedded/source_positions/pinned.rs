//! Positions for text that is inserted into SQL but not written there.
//!
//! A line of SQL normally maps to the source line after the one before it. A
//! newline that arrives inside a constant has no source line of its own, so
//! every line of the inserted text is tied to the line that inserts it.

use super::EmbeddedSqlSourcePosition;
use crate::embedded::EmbeddedSqlCall;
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

impl EmbeddedSqlSourcePosition {
    /// How many lines into a run of inserted text `line:column` of the SQL
    /// is, or 0 outside one. Inserted text shares one source line, so this is
    /// what tells two statements in it apart.
    pub fn inserted_row(positions: &[Self], line: usize, column: usize) -> usize {
        let end = positions.partition_point(|position| {
            (position.sql_line as usize, position.sql_column as usize) <= (line, column)
        });
        let run = positions[..end].iter().rev();
        let Some(governing) = run.clone().next() else {
            return 0;
        };
        // A later line counts down from the entry, so it has a line of its own.
        if !governing.inserted || governing.sql_line as usize != line {
            return 0;
        }
        let first = run
            .take_while(|position| {
                position.inserted
                    && position.source_line == governing.source_line
                    && position.source_path == governing.source_path
            })
            .last()
            .map_or(governing.sql_line, |position| position.sql_line);
        (governing.sql_line - first) as usize + 1
    }
}

impl EmbeddedSqlCall {
    pub(crate) fn inserted_row(&self, line: usize, column: usize) -> usize {
        EmbeddedSqlSourcePosition::inserted_row(&self.sql_source_positions, line, column)
    }
}

fn entry(sql_line: u32, source_line: u32, path: Option<&Path>) -> EmbeddedSqlSourcePosition {
    EmbeddedSqlSourcePosition {
        sql_line,
        sql_column: 1,
        source_line,
        source_path: path.map(Path::to_path_buf),
        inserted: true,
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
    let (line, path) = split.checked_sub(1).map(|index| &positions[index]).map_or(
        (first_line + at.0 - 1, None),
        |position| {
            (
                position.source_line + at.0 - position.sql_line,
                position.source_path.clone(),
            )
        },
    );
    for position in &mut positions[split..] {
        if position.sql_line == at.0 {
            position.sql_column = end + position.sql_column.saturating_sub(at.1 + width);
        }
        position.sql_line += added;
    }
    positions.splice(
        split..split,
        (1..=added).map(|offset| entry(at.0 + offset, line, path.as_deref())),
    );
}
