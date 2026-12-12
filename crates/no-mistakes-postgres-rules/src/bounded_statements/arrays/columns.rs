use no_mistakes_postgres_engine::{CatalogColumn, CatalogTable};

pub(in crate::bounded_statements) fn column_type<'a>(
    table: &'a CatalogTable,
    aliases: &[String],
    requested: &str,
) -> Option<&'a CatalogColumn> {
    if !aliases.is_empty() && !has_column_order(&table.columns) {
        return None;
    }
    let mut matches = table
        .columns
        .iter()
        .enumerate()
        .filter_map(|(index, column)| {
            (visible_name(column, aliases, index) == requested).then_some(column)
        });
    let column = matches.next()?;
    matches.next().is_none().then_some(column)
}

pub(in crate::bounded_statements) fn has_column_order(columns: &[CatalogColumn]) -> bool {
    columns.len() == 1
        || (columns.iter().all(|column| column.ordinal_position > 0)
            && columns
                .windows(2)
                .all(|pair| pair[0].ordinal_position != pair[1].ordinal_position))
}

/// Visible columns follow catalog ordinals. Dropped-column gaps occupy no alias slots.
pub(in crate::bounded_statements) fn visible_name<'a>(
    column: &'a CatalogColumn,
    aliases: &'a [String],
    index: usize,
) -> &'a str {
    aliases
        .get(index)
        .map_or(column.name.as_str(), String::as_str)
}
