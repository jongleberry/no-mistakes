use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, SelectItem, TableFactor};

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
    let select = crate::output_label::leftmost_output(&subquery.body).as_select()?;
    select
        .projection
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let expr = match item {
                SelectItem::ExprWithAlias { expr, .. } | SelectItem::UnnamedExpr(expr) => expr,
                _ => return None,
            };
            if matches!(
                unwrap_expr(expr),
                Expr::Wildcard(_) | Expr::QualifiedWildcard(_, _)
            ) {
                return None;
            }
            alias
                .as_ref()
                .and_then(|alias| alias.columns.get(index))
                .map(|column| ident_key(&column.name))
                .or_else(|| super::output_label(item, &select.from))
        })
        .collect()
}
