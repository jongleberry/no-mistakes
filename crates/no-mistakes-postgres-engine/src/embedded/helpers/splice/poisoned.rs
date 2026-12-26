//! Map a poisoned const-member coordinate across helper splicing.
use super::super::{split::coordinate, unpublish::unpublish};

pub(super) fn internal_offset(
    sql_text: &str,
    placeholders: &[(u32, u32)],
    position: Option<(u32, u32)>,
) -> Option<usize> {
    let target = position?;
    let (mut line, mut col) = (1u32, 1u32);
    let at = sql_text.char_indices().find_map(|(offset, ch)| {
        if (line, col) == target {
            return Some(offset);
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
        None
    })?;
    let prefix = sql_text.get(..at)?;
    let before: Vec<_> = placeholders
        .iter()
        .copied()
        .filter(|&pos| pos < target)
        .collect();
    unpublish(prefix, &before).map(|text| text.len())
}

pub(super) fn coordinate_at(published_sql: &str, offset: usize) -> Option<(u32, u32)> {
    (offset <= published_sql.len()).then(|| coordinate(published_sql, offset))
}
