use crate::embedded::{
    EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlSourcePosition, SqlByteOrigins,
};
use std::path::PathBuf;

pub struct Positions<'a> {
    sql: &'a str,
    ascii: bool,
    line_starts: Vec<usize>,
    offsets: &'a SqlByteOrigins,
    positions: &'a [EmbeddedSqlSourcePosition],
    call_line: usize,
    base_line: usize,
    inserted_call: bool,
}

impl<'a> Positions<'a> {
    pub fn new(call: &'a EmbeddedSqlCall, variant_index: usize) -> Self {
        let variant = call
            .variants
            .get(variant_index)
            .filter(|_| !call.mirrors_single_variant());
        let (sql, offsets, positions, base_line) = if let Some(variant) = variant {
            (
                variant.sql_text.as_str(),
                &variant.sql_source_offsets,
                variant.sql_source_positions.as_slice(),
                variant.line,
            )
        } else {
            let base = if call.kind == EmbeddedSqlKind::Inline {
                call.line
            } else {
                call.declaration_line.unwrap_or(call.line)
            };
            (
                call.sql_text.as_deref().unwrap_or_default(),
                &call.sql_source_offsets,
                call.sql_source_positions.as_slice(),
                base,
            )
        };
        Self {
            sql,
            ascii: sql.is_ascii(),
            line_starts: std::iter::once(0)
                .chain(sql.match_indices('\n').map(|(offset, _)| offset + 1))
                .collect(),
            offsets,
            positions,
            call_line: call.line as usize,
            base_line: base_line as usize,
            inserted_call: super::reasons_in_sql::has_inserted_text(call),
        }
    }

    pub fn sql(&self) -> &'a str {
        self.sql
    }

    pub fn source(&self, line: usize, column: usize) -> (Option<PathBuf>, usize, usize) {
        let (path, origin_line, offset, _) = self.origin(line, column);
        let report_line = if path.is_some() {
            self.call_line
        } else {
            origin_line
        };
        (path, report_line, offset.unwrap_or(column))
    }

    pub fn origin(
        &self,
        line: usize,
        column: usize,
    ) -> (Option<PathBuf>, usize, Option<usize>, usize) {
        let start = self.positions.partition_point(|position| {
            (position.sql_line as usize, position.sql_column as usize) <= (line, column)
        });
        let position = start
            .checked_sub(1)
            .and_then(|index| self.positions.get(index));
        let path = position.and_then(|position| position.source_path.clone());
        let source_line = if let Some(position) = position {
            position.source_line as usize + line.saturating_sub(position.sql_line as usize)
        } else {
            self.base_line.saturating_add(line.saturating_sub(1))
        };
        let offset = self.mapped_offset(line, column);
        let fragment_column = position
            .filter(|pos| pos.sql_line as usize == line)
            .map_or(column, |pos| column - pos.sql_column as usize + 1);
        (
            path,
            source_line,
            offset.map(|offset| offset as usize),
            fragment_column,
        )
    }

    /// Whether any reading of the call holds inserted text. Every reading
    /// then numbers its locks with [`places`](crate::lock_inventory::places),
    /// so that one lock gets one place in all of them.
    pub fn numbers_places(&self) -> bool {
        self.inserted_call
    }

    pub fn inserted_row(&self, line: usize, column: usize) -> usize {
        EmbeddedSqlSourcePosition::inserted_row(self.positions, line, column)
    }

    pub fn mapped_offset(&self, line: usize, column: usize) -> Option<u32> {
        self.byte_offset(line, column)
            .and_then(|offset| self.offsets.get(offset))
            .filter(|offset| *offset != 0)
    }

    pub fn byte_offset(&self, line: usize, column: usize) -> Option<usize> {
        let start = *self.line_starts.get(line.checked_sub(1)?)?;
        let column = column.checked_sub(1)?;
        if self.ascii {
            return start.checked_add(column);
        }
        self.sql
            .get(start..)?
            .char_indices()
            .nth(column)
            .map(|(offset, _)| start + offset)
    }
}

#[cfg(test)]
mod tests;
