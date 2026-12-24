//! Which column of a derived query an outer condition names.
use crate::statements::{SqlBoundItemKind, SqlBoundOutput, SqlBoundPin, SqlBoundQuery};
use std::collections::BTreeMap;

/// `h.id` is unnamed among the outputs, but it projects `id`.
pub(super) fn name(output: &SqlBoundOutput) -> Option<&str> {
    output.name.as_deref().or(output
        .source_column
        .as_ref()
        .map(|(_, column)| column.as_str()))
}

/// `SELECT *` over one base table keeps the names of its columns.
pub(super) fn wildcard(
    query: &SqlBoundQuery,
    aliases: &[String],
    column: &str,
    pin: &SqlBoundPin,
    planned: &mut BTreeMap<Vec<usize>, Vec<(String, SqlBoundPin)>>,
) {
    let [item] = query.items.as_slice() else {
        return;
    };
    // Only a wildcard leaves the outputs of a query over one table empty.
    if aliases.is_empty()
        && query.outputs.is_empty()
        && matches!(item.kind, SqlBoundItemKind::Table(_))
    {
        planned
            .entry(vec![0])
            .or_default()
            .push((column.to_owned(), pin.clone()));
    }
}
