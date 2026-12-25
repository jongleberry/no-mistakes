//! Where a named import's text is reported when its module is not named: on
//! the executor file's line that inserts it.

use crate::embedded::source_positions::pinned;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use std::path::Path;

/// `sql` from `origin`, inserted on the executor file's `line`.
///
/// Positions the text already has name `origin` and stand. The text before the
/// first of them names no file, so its own lines would be counted down the
/// executor's; all of it reads from `line`.
pub fn imported(sql: RecoveredSql, origin: &Path, line: u32) -> RecoveredSql {
    let mut sql = sql.with_source_file(origin);
    let first = sql.positions.first().map(|p| (p.sql_line, p.sql_column));
    let unnamed: Vec<_> = pinned(&sql.sql, line, None)
        .into_iter()
        .take_while(|p| first.is_none_or(|first| (p.sql_line, p.sql_column) < first))
        .collect();
    if !unnamed.is_empty() {
        sql.line = line;
        sql.positions.splice(0..0, unnamed);
    }
    sql
}

/// `text` read from another module, with every SQL line pinned to `line`.
pub fn pinned_in_module(text: &str, line: u32, origin: &Path) -> RecoveredSql {
    RecoveredSql {
        origins: vec![0; text.len()],
        sql: text.to_owned(),
        line,
        positions: pinned(text, line, Some(origin)),
        invocations: Default::default(),
    }
}
