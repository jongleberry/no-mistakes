use crate::idents::ident_key;
use crate::output_label::{EnclosingColumnName, OuterCteOutputs};
use sqlparser::ast::{Query, TableAlias, TableFactor};

pub(in crate::statements::keyed_lookups) fn derived_columns(
    factor: &TableFactor,
) -> Option<Vec<String>> {
    if let Some(columns) = crate::statements::table_function::scalar_factor_columns(factor) {
        return Some(columns);
    }
    let TableFactor::Derived {
        subquery, alias, ..
    } = factor
    else {
        return None;
    };
    query_columns(subquery, alias.as_ref(), None, None)
}

pub(in crate::statements::keyed_lookups) fn query_columns(
    query: &Query,
    alias: Option<&TableAlias>,
    outer_ctes: Option<OuterCteOutputs<'_>>,
    outer_columns: Option<EnclosingColumnName<'_>>,
) -> Option<Vec<String>> {
    if let Some((width, _)) = super::query_values_shape(query, alias) {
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
    crate::output_label::query_projection_labels_with_ctes(query, outer_ctes, outer_columns)?
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            alias
                .and_then(|alias| alias.columns.get(index))
                .map(|column| ident_key(&column.name))
                .or(label)
        })
        .collect()
}
