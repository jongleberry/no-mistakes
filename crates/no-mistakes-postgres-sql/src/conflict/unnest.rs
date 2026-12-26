//! Safe wildcard expansion for a single `unnest(...)` source of one-dimensional scalar arrays.
use crate::idents::{ident_key, pg_quote_ident, unwrap_expr};
use sqlparser::ast::{
    ArrayElemTypeDef, DataType, Expr, FunctionArg, FunctionArgExpr, ObjectName, ObjectNamePart,
    Select, SelectItem, SelectItemQualifiedWildcardKind, SetExpr, TableAlias, TableFactor, Value,
    WildcardAdditionalOptions,
};
use std::collections::BTreeSet;

mod format;
mod wildcard;
use format::UNNEST_POS_PREFIX;
pub use format::{format_unnest_positions, unnest_position_label};

pub(super) enum SelectExpansion {
    Mapped(Vec<String>),
    UnexpandedWildcard,
    Other,
}

pub(super) fn expand_select_list(body: &SetExpr) -> SelectExpansion {
    let SetExpr::Select(select) = body else {
        return if wildcard::set_expr_has_wildcard(body) {
            SelectExpansion::UnexpandedWildcard
        } else {
            SelectExpansion::Other
        };
    };
    if !wildcard::set_expr_has_wildcard(body) {
        return SelectExpansion::Mapped(
            select
                .projection
                .iter()
                .filter_map(super::single_row::projection_expr)
                .map(ToString::to_string)
                .collect(),
        );
    }
    expand_single_unnest_wildcard(select)
        .map_or(SelectExpansion::UnexpandedWildcard, SelectExpansion::Mapped)
}

fn wildcard_qualifier(select: &Select) -> Option<Option<String>> {
    let [item] = select.projection.as_slice() else {
        return None;
    };
    let plain = WildcardAdditionalOptions::default();
    match item {
        SelectItem::Wildcard(options) if *options == plain => Some(None),
        SelectItem::QualifiedWildcard(
            SelectItemQualifiedWildcardKind::ObjectName(name),
            options,
        ) if *options == plain => {
            let [ObjectNamePart::Identifier(ident)] = name.0.as_slice() else {
                return None;
            };
            Some(Some(ident_key(ident)))
        }
        _ => None,
    }
}

fn expand_single_unnest_wildcard(select: &Select) -> Option<Vec<String>> {
    let requested_qualifier = wildcard_qualifier(select)?;
    let [from] = select.from.as_slice() else {
        return None;
    };
    if !from.joins.is_empty() {
        return None;
    }
    let (array_exprs, alias) = single_unnest_source(&from.relation)?;
    if array_exprs.is_empty() || !array_exprs.iter().copied().all(is_one_dim_scalar_array) {
        return None;
    }
    let qualifier = alias
        .map(|alias| ident_key(&alias.name))
        .unwrap_or_else(|| "unnest".to_string());
    if requested_qualifier
        .as_deref()
        .is_some_and(|requested| requested != qualifier)
    {
        return None;
    }
    let alias_cols = valid_alias_columns(alias, array_exprs.len())?;
    let qual = pg_quote_ident(&qualifier);
    let default_unnest = alias.is_some()
        && array_exprs.len() > 1
        && array_exprs.len() - alias_cols.len() == 1
        && !alias_cols.iter().any(|col| col == "unnest");
    let cols = (0..array_exprs.len())
        .map(|i| match alias_cols.get(i) {
            Some(col) => format!("{qual}.{}", pg_quote_ident(col)),
            None if array_exprs.len() == 1 && alias.is_some() => format!("{qual}.{qual}"),
            None if array_exprs.len() == 1 || default_unnest => format!("{qual}.unnest"),
            None => format!("{UNNEST_POS_PREFIX}{}\"", i + 1),
        })
        .collect();
    Some(cols)
}

fn single_unnest_source(factor: &TableFactor) -> Option<(Vec<&Expr>, Option<&TableAlias>)> {
    match factor {
        TableFactor::UNNEST {
            alias,
            array_exprs,
            with_offset: false,
            with_ordinality: false,
            ..
        } => Some((array_exprs.iter().collect(), alias.as_ref())),
        TableFactor::Table {
            name,
            args: Some(args),
            with_ordinality: false,
            alias,
            ..
        } => single_pg_catalog_unnest_arg(name, &args.args).map(|arg| (vec![arg], alias.as_ref())),
        _ => None,
    }
}

fn single_pg_catalog_unnest_arg<'a>(
    name: &ObjectName,
    args: &'a [FunctionArg],
) -> Option<&'a Expr> {
    let [ObjectNamePart::Identifier(schema), ObjectNamePart::Identifier(func)] = name.0.as_slice()
    else {
        return None;
    };
    if ident_key(schema) != "pg_catalog"
        || func.quote_style.is_some()
        || ident_key(func) != "unnest"
    {
        return None;
    }
    let [FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))] = args else {
        return None;
    };
    Some(expr)
}

fn valid_alias_columns(alias: Option<&TableAlias>, count: usize) -> Option<Vec<String>> {
    let Some(alias) = alias else {
        return Some(Vec::new());
    };
    if alias.columns.len() > count {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut cols = Vec::with_capacity(alias.columns.len());
    for column in &alias.columns {
        if column.data_type.is_some() {
            return None;
        }
        let key = ident_key(&column.name);
        if !seen.insert(key.clone()) {
            return None;
        }
        cols.push(key);
    }
    Some(cols)
}

fn is_one_dim_scalar_array(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Cast {
            data_type: DataType::Array(elem),
            ..
        } => is_one_dim_array_elem(elem),
        Expr::TypedString(typed) => {
            matches!(&typed.data_type, DataType::Array(elem) if is_one_dim_array_elem(elem))
        }
        Expr::Array(array) => {
            !array.elem.is_empty() && array.elem.iter().all(is_scalar_array_element)
        }
        _ => false,
    }
}

fn is_one_dim_array_elem(elem: &ArrayElemTypeDef) -> bool {
    matches!(
        elem,
        ArrayElemTypeDef::SquareBracket(inner, _) | ArrayElemTypeDef::Qualified(inner, _)
            if !matches!(
                inner.as_ref(),
                DataType::Array(_)
                    | DataType::Custom(_, _)
                    | DataType::Struct(_, _)
                    | DataType::Tuple(_)
                    | DataType::Unspecified
            )
    )
}

fn is_scalar_array_element(expr: &Expr) -> bool {
    matches!(unwrap_expr(expr), Expr::Value(value) if !matches!(value.value, Value::Placeholder(_)))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
