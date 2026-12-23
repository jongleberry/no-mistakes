//! The words of a relation name and where it starts.
use crate::idents::ident_key;
use sqlparser::ast::ObjectName;

pub(super) fn parts(name: &ObjectName) -> Vec<String> {
    name.0
        .iter()
        .filter_map(|part| part.as_ident())
        .map(ident_key)
        .collect()
}

/// Where a name starts, one-based.
pub(super) fn position(name: &ObjectName) -> (u32, u32) {
    let start = name.0.first().and_then(|part| part.as_ident());
    start.map_or((1, 1), |ident| {
        let start = ident.span.start;
        (start.line.max(1) as u32, start.column.max(1) as u32)
    })
}
