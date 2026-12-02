use crate::idents::ident_key;
use sqlparser::ast::TableFactor;

pub(in crate::statements::keyed_lookups) fn derived_columns(
    factor: &TableFactor,
) -> Option<Vec<String>> {
    if let Some(columns) = crate::statements::table_function::scalar_factor_columns(factor) {
        return Some(columns);
    }
    if let Some((width, alias)) = super::derived_output_values_shape(factor) {
        return Some(
            (0..width)
                .map(|index| {
                    alias
                        .and_then(|alias| alias.columns.get(index))
                        .map_or_else(
                            || format!("column{}", index + 1),
                            |column| ident_key(&column.name),
                        )
                })
                .collect(),
        );
    }
    let TableFactor::Derived {
        subquery, alias, ..
    } = factor
    else {
        return None;
    };
    crate::output_label::query_projection_labels(subquery)?
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            alias
                .as_ref()
                .and_then(|alias| alias.columns.get(index))
                .map(|column| ident_key(&column.name))
                .or(label)
        })
        .collect()
}
