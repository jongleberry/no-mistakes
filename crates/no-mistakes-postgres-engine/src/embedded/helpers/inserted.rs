//! Where an imported constant is reported: in the module that declares it, or
//! on the executor file's line that inserts it.

use super::split::with_origin_entry;
use crate::embedded::source_positions::pinned;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use std::path::Path;

/// `sql` from `origin`, inserted on the executor file's `line`.
///
/// `located` reports all of it in `origin`. Otherwise only the part that
/// already maps to `origin`'s lines does: the text before the first such
/// position names no file, so its lines would be counted down the executor's.
pub fn imported(sql: RecoveredSql, origin: &Path, line: u32, located: bool) -> RecoveredSql {
    let sql = if located { with_origin_entry(sql) } else { sql };
    let mut sql = sql.with_source_file(origin);
    for position in &mut sql.positions {
        position.inserted_line = Some(line);
    }
    if !located {
        let first = sql.positions.first().map(|p| (p.sql_line, p.sql_column));
        let unnamed: Vec<_> = pinned(&sql.sql, line, None)
            .into_iter()
            .take_while(|p| first.is_none_or(|first| (p.sql_line, p.sql_column) < first))
            .collect();
        if !unnamed.is_empty() {
            sql.line = line;
            sql.positions.splice(0..0, unnamed);
        }
    }
    sql
}
