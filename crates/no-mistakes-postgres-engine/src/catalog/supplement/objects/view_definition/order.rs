use no_mistakes_postgres_sql::{
    idents::{ident_key, unwrap_expr},
    implicit_output_label,
};
use sqlparser::ast::{
    Expr, OrderByExpr, OrderByKind, Select, SelectItem, SetExpr, Statement, Value, ValueWithSpan,
};

type Output<'a> = (String, &'a Expr);

pub(super) fn normalize_aliases(statements: &mut [Statement]) {
    normalize(statements, |key, outputs| {
        let Expr::Identifier(ident) = key else {
            return None;
        };
        if super::relations::is_keyword(ident) {
            return None;
        }
        let name = ident_key(ident);
        unique_position(outputs, |(output, _)| output == &name)
    });
}

pub(super) fn normalize_inputs(statements: &mut [Statement]) {
    normalize(statements, |key, outputs| {
        let input = match key {
            Expr::Value(ValueWithSpan {
                value: Value::Number(number, _),
                ..
            }) => {
                let index = number.parse::<usize>().ok()?.checked_sub(1)?;
                let expression = unwrap_expr(outputs.get(index)?.1);
                if !is_column(expression) {
                    return None;
                }
                expression
            }
            expression => expression,
        };
        let matches = |(_, expression): &Output<'_>| unwrap_expr(expression) == input;
        if is_column(input) {
            // Repeated projections of the same column have the same sort value.
            return outputs.iter().position(matches);
        }
        // Repeated computed expressions can represent separate volatile evaluations.
        unique_position(outputs, matches)
    });
}

fn is_column(expression: &Expr) -> bool {
    matches!(
        expression,
        Expr::Identifier(_) | Expr::CompoundIdentifier(_)
    )
}

pub(super) fn normalize_grouping(statements: &mut [Statement]) {
    let Some((select, keys)) = ordered_select(statements) else {
        return;
    };
    for item in &mut select.projection {
        if let SelectItem::ExprWithAlias { expr, .. } | SelectItem::UnnamedExpr(expr) = item {
            if let Expr::Nested(inner) = expr {
                *expr = unwrap_expr(inner).clone();
            }
            strip_cast_grouping(expr);
        }
    }
    for key in keys {
        strip_cast_grouping(&mut key.expr);
    }
}

fn strip_cast_grouping(expression: &mut Expr) {
    if matches!(unwrap_expr(expression), Expr::Cast { .. }) {
        *expression = crate::catalog::nesting::strip_redundant_nesting(expression.clone());
    }
}

fn normalize(
    statements: &mut [Statement],
    position: impl Fn(&Expr, &[Output<'_>]) -> Option<usize>,
) {
    let Some((select, keys)) = ordered_select(statements) else {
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

fn ordered_select(statements: &mut [Statement]) -> Option<(&mut Select, &mut [OrderByExpr])> {
    let [Statement::Query(query)] = statements else {
        return None;
    };
    let (SetExpr::Select(select), OrderByKind::Expressions(keys)) =
        (query.body.as_mut(), &mut query.order_by.as_mut()?.kind)
    else {
        return None;
    };
    Some((select, keys))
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
