use super::{column_name, relation};
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    Expr, FunctionArg, FunctionArgExpr, FunctionArguments, GroupByExpr, Query, SelectItem, SetExpr,
    Value,
};

pub(in crate::catalog) fn grouped_count(query: &Query) -> Option<(String, String)> {
    grouped_count_with(query, false)
}

pub(in crate::catalog) fn grouped_count_equivalent(query: &Query) -> Option<(String, String)> {
    grouped_count_with(query, true)
}

fn grouped_count_with(query: &Query, allow_authored_spellings: bool) -> Option<(String, String)> {
    if query.with.is_some() || query.limit_clause.is_some() || query.fetch.is_some() {
        return None;
    }
    let SetExpr::Select(select) = &*query.body else {
        return None;
    };
    if select.selection.is_some() || select.having.is_some() || select.distinct.is_some() {
        return None;
    }
    let [from] = select.from.as_slice() else {
        return None;
    };
    let (table, qualifier) = relation(from)?;
    let GroupByExpr::Expressions(columns, modifiers) = &select.group_by else {
        return None;
    };
    let [key] = columns.as_slice() else {
        return None;
    };
    let key = resolved_column_name(
        key,
        &select.projection,
        &qualifier,
        allow_authored_spellings,
    )?;
    if let Some(order) = &query.order_by {
        let sqlparser::ast::OrderByKind::Expressions(expressions) = &order.kind else {
            return None;
        };
        if !expressions.iter().all(|order| {
            resolved_column_name(
                &order.expr,
                &select.projection,
                &qualifier,
                allow_authored_spellings,
            )
            .as_ref()
                == Some(&key)
        }) {
            return None;
        }
    }
    let mut has_count = false;
    let mut has_key = false;
    for item in &select.projection {
        let expression = match item {
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => expr,
            _ => return None,
        };
        if is_count_star(expression, allow_authored_spellings) {
            has_count = true;
        } else if column_name(expression, &qualifier).as_ref() == Some(&key) {
            has_key = true;
        } else {
            return None;
        }
    }
    (modifiers.is_empty() && has_key && has_count).then_some((table, key))
}

fn resolved_column_name(
    expression: &Expr,
    projection: &[SelectItem],
    qualifier: &str,
    allow_authored_spellings: bool,
) -> Option<String> {
    if allow_authored_spellings {
        if let Expr::Value(value) = unwrap_expr(expression) {
            if let Value::Number(raw, false) = &value.value {
                let index = raw.parse::<usize>().ok()?;
                let item = index.checked_sub(1).and_then(|idx| projection.get(idx))?;
                let expr = match item {
                    SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => expr,
                    _ => return None,
                };
                return column_name(expr, qualifier);
            }
            return None;
        }
    }
    column_name(expression, qualifier)
}

fn is_count_star(expression: &Expr, allow_authored_spellings: bool) -> bool {
    let Expr::Function(function) = unwrap_expr(expression) else {
        return false;
    };
    let is_count = match function.name.0.as_slice() {
        [name] => name.as_ident().is_some_and(|n| ident_key(n) == "count"),
        [schema, name] if allow_authored_spellings => {
            schema
                .as_ident()
                .is_some_and(|s| ident_key(s) == "pg_catalog")
                && name.as_ident().is_some_and(|n| ident_key(n) == "count")
        }
        _ => false,
    };
    is_count
        && function.filter.is_none()
        && function.over.is_none()
        && matches!(&function.args, FunctionArguments::List(list)
            if list.duplicate_treatment.is_none() && list.clauses.is_empty()
            && matches!(list.args.as_slice(), [FunctionArg::Unnamed(FunctionArgExpr::Wildcard)]))
}
