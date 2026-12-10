use no_mistakes_postgres_sql::{
    idents::{ident_key, unwrap_expr},
    implicit_output_label,
};
use sqlparser::ast::{Expr, OrderByKind, SelectItem, SetExpr, Statement, Value};

type Output<'a> = (String, &'a Expr);

pub(super) fn normalize_aliases(statements: &mut [Statement]) {
    normalize(statements, |key, outputs| {
        let Expr::Identifier(ident) = key else {
            return None;
        };
        let name = ident_key(ident);
        unique_position(outputs, |(output, _)| output == &name)
    });
}

pub(super) fn normalize_inputs(statements: &mut [Statement]) {
    normalize(statements, |key, outputs| {
        if !matches!(key, Expr::Identifier(_) | Expr::CompoundIdentifier(_)) {
            return None;
        }
        unique_position(outputs, |(_, expression)| unwrap_expr(expression) == key)
    });
}

fn normalize(
    statements: &mut [Statement],
    position: impl Fn(&Expr, &[Output<'_>]) -> Option<usize>,
) {
    let [Statement::Query(query)] = statements else {
        return;
    };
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
        if let Some(position) = position(unwrap_expr(&key.expr), &outputs) {
            key.expr = Expr::value(Value::Number((position + 1).to_string(), false));
        }
    }
}

fn output(item: &SelectItem) -> Option<Output<'_>> {
    match item {
        SelectItem::ExprWithAlias { expr, alias } => Some((ident_key(alias), expr)),
        SelectItem::UnnamedExpr(expr) => Some((implicit_output_label(expr)?, expr)),
        _ => None,
    }
}

fn unique_position(outputs: &[Output<'_>], matches: impl Fn(&Output<'_>) -> bool) -> Option<usize> {
    let mut positions = outputs
        .iter()
        .enumerate()
        .filter(|(_, output)| matches(output));
    let (position, _) = positions.next()?;
    positions.next().is_none().then_some(position)
}
