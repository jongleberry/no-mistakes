use super::{push, SqlJsonWriteFact, SqlWriteColumns};
use crate::{idents::unwrap_expr, statements::row_values::elements};
use sqlparser::ast::{
    Expr, Insert, Select, SelectItem, SetExpr, TableFactor, WildcardAdditionalOptions,
};

struct Target<'a> {
    table: &'a str,
    /// The columns that the values line up with.
    columns: &'a [String],
    /// Every column of the `SET` list. `None` for an `INSERT`, which writes `columns`.
    set: Option<&'a SqlWriteColumns>,
}

pub(super) fn insert(table: &str, insert: &Insert, out: &mut Vec<SqlJsonWriteFact>) {
    let columns: Vec<_> = insert.columns.iter().map(super::column_name).collect();
    if let Some(source) = &insert.source {
        let target = Target {
            table,
            columns: &columns,
            set: None,
        };
        rows(&target, &source.body, out);
    }
}

/// `SET (…) = …` takes a row constructor or a sub-`SELECT`.
pub(super) fn column_list(
    table: &str,
    columns: &[String],
    set: &SqlWriteColumns,
    value: &Expr,
    out: &mut Vec<SqlJsonWriteFact>,
) {
    let target = Target {
        table,
        columns,
        set: Some(set),
    };
    if let Expr::Subquery(query) = unwrap_expr(value) {
        rows(&target, &query.body, out);
    } else if let Some(values) = elements(value) {
        row(&target, values, out);
    }
}

fn rows(target: &Target<'_>, body: &SetExpr, out: &mut Vec<SqlJsonWriteFact>) {
    match body {
        SetExpr::Values(values) => {
            for values in &values.rows {
                row(target, values.iter().map(Some), out);
            }
        }
        SetExpr::Select(select) => {
            if let Some(body) = derived_star(select) {
                rows(target, body, out);
            } else {
                let values = select.projection.iter().map(|item| match item {
                    SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
                        Some(expr)
                    }
                    _ => None,
                });
                row(target, values, out);
            }
        }
        SetExpr::Query(query) => rows(target, &query.body, out),
        SetExpr::SetOperation { left, right, .. } => {
            rows(target, left, out);
            rows(target, right, out);
        }
        _ => {}
    }
}

fn derived_star(select: &Select) -> Option<&SetExpr> {
    let [SelectItem::Wildcard(WildcardAdditionalOptions {
        opt_ilike: None,
        opt_exclude: None,
        opt_except: None,
        opt_replace: None,
        opt_rename: None,
        opt_alias: None,
        ..
    })] = select.projection.as_slice()
    else {
        return None;
    };
    let [from] = select.from.as_slice() else {
        return None;
    };
    if !from.joins.is_empty() {
        return None;
    }
    match &from.relation {
        TableFactor::Derived { subquery, .. } => Some(&subquery.body),
        _ => None,
    }
}

/// `None` is a value of unknown width, such as `t.*`. It leaves the later values
/// without a position, but cannot hide a literal JSON expression among them.
fn row<'a>(
    target: &Target<'_>,
    values: impl IntoIterator<Item = Option<&'a Expr>>,
    out: &mut Vec<SqlJsonWriteFact>,
) {
    let mut width = Some(0);
    let mut placed = Vec::new();
    for value in values {
        if let Some(value) = value {
            placed.push((width, value));
            width = width.map(|width| width + 1);
        } else {
            width = None;
        }
    }
    let written = match target.set {
        Some(set) => set.clone(),
        None if target.columns.is_empty() => SqlWriteColumns::Positional(width),
        None => SqlWriteColumns::Named(target.columns.to_vec()),
    };
    for (index, value) in placed {
        let column = index.and_then(|index| target.columns.get(index)).cloned();
        push(target.table, column, index, &written, value, out);
    }
}
