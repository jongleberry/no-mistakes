//! Reason comments written in the SQL of a call.

use super::{FileInventory, Positions};
use crate::embedded::EmbeddedSqlCall;
use crate::lock_inventory::reasons::{self, Reason};
use std::collections::BTreeMap;

/// Whether any reading of `call` holds text that is not written where it runs.
pub(super) fn has_inserted_text(call: &EmbeddedSqlCall) -> bool {
    std::iter::once(&call.sql_source_positions)
        .chain(call.variants.iter().map(|v| &v.sql_source_positions))
        .flatten()
        .any(|position| position.inserted)
}

/// The comments of one reading, by SQL line.
pub(super) struct SqlReasons {
    lines: BTreeMap<usize, Reason>,
    window: usize,
}

impl SqlReasons {
    pub(super) fn new(positions: &Positions<'_>, marker: &str, window: usize) -> Self {
        let lines = reasons::sql_markers(positions.sql(), marker)
            .into_iter()
            .map(|(line, _, reason)| (line, reason))
            .collect();
        Self { lines, window }
    }

    /// The reason of a site decided here, as `Occurrence::routine_reason`
    /// takes it. `None` leaves the site to the comments of the file.
    pub(super) fn above(&self, line: usize) -> Option<Option<Reason>> {
        self.lines
            .range(line.saturating_sub(self.window)..=line)
            .next_back()
            .map(|(_, reason)| Some(reason.clone()))
    }
}

/// Without inserted text SQL lines follow source lines, so the comments join
/// those of the file.
pub(super) fn record(row: &mut FileInventory, positions: &Positions<'_>, marker: &str) {
    for (line, column, reason) in reasons::sql_markers(positions.sql(), marker) {
        let (source_file, source_line, _, _) = positions.origin(line, column);
        if source_file.is_none() {
            row.reason_lines.insert(source_line, reason);
        }
    }
}
