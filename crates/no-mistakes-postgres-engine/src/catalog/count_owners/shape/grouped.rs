use super::{column_name, relation};
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    Expr, FunctionArg, FunctionArgExpr, FunctionArguments, GroupByExpr, Query, SelectItem, SetExpr,
};

pub(in crate::catalog::count_owners) fn grouped_count(query: &Query) -> Option<(String, String)> {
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
    let key = column_name(key, &qualifier)?;
    if let Some(order) = &query.order_by {
        let sqlparser::ast::OrderByKind::Expressions(expressions) = &order.kind else {
            return None;
        };
        if !expressions
            .iter()
            .all(|order| column_name(&order.expr, &qualifier).as_ref() == Some(&key))
        {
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
        if is_count_star(expression) {
            has_count = true;
        } else if column_name(expression, &qualifier).as_ref() == Some(&key) {
            has_key = true;
        } else {
            return None;
        }
    }
    (modifiers.is_empty() && has_key && has_count).then_some((table, key))
}

fn is_count_star(expression: &Expr) -> bool {
    let Expr::Function(function) = unwrap_expr(expression) else {
        return false;
    };
    let [name] = function.name.0.as_slice() else {
        return false;
    };
    name.as_ident()
        .is_some_and(|name| ident_key(name) == "count")
        && function.filter.is_none()
        && function.over.is_none()
        && matches!(&function.args, FunctionArguments::List(list)
            if list.duplicate_treatment.is_none() && list.clauses.is_empty()
            && matches!(list.args.as_slice(), [FunctionArg::Unnamed(FunctionArgExpr::Wildcard)]))
}
