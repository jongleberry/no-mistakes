use no_mistakes_postgres_sql::{
    idents::{ident_key, unwrap_expr},
    implicit_output_label,
};
use sqlparser::ast::{Expr, OrderByKind, Query, SelectItem, SetExpr, Value, ValueWithSpan};

pub(super) fn normalize(query: &mut Query) {
    let Some(order_by) = &mut query.order_by else {
        return;
    };
    let (SetExpr::Select(select), OrderByKind::Expressions(keys)) =
        (query.body.as_ref(), &mut order_by.kind)
    else {
        return;
    };
    let Some(outputs) = select
        .projection
        .iter()
        .map(output)
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    for key in keys {
        if let Some(expression) = bound_output(unwrap_expr(&key.expr), &outputs) {
            key.expr = expression.clone();
        }
    }
}

fn output(item: &SelectItem) -> Option<(String, &Expr)> {
    match item {
        SelectItem::ExprWithAlias { expr, alias } => Some((ident_key(alias), expr)),
        SelectItem::UnnamedExpr(expr) => Some((implicit_output_label(expr)?, expr)),
        _ => None,
    }
}

fn bound_output<'a>(key: &Expr, outputs: &[(String, &'a Expr)]) -> Option<&'a Expr> {
    match key {
        Expr::Value(ValueWithSpan {
            value: Value::Number(number, _),
            ..
        }) => {
            let position = number.parse::<usize>().ok()?.checked_sub(1)?;
            outputs.get(position).map(|(_, expr)| *expr)
        }
        Expr::Identifier(ident) => {
            let name = ident_key(ident);
            let mut matching = outputs.iter().filter(|(output, _)| output == &name);
            let (_, expr) = matching.next()?;
            matching.next().is_none().then_some(*expr)
        }
        _ => None,
    }
}
