use crate::idents::unwrap_expr;
use sqlparser::ast::{DataType, Expr, SelectItem, SetExpr, TableFactor, UnaryOperator, Value};

pub(super) fn exact_numeric_id(factor: &TableFactor, columns: &[String]) -> bool {
    let TableFactor::Derived { subquery, .. } = factor else {
        return false;
    };
    let mut ids = columns.iter().enumerate().filter(|(_, name)| *name == "id");
    let (Some((position, _)), None) = (ids.next(), ids.next()) else {
        return false;
    };
    let mut body = subquery.body.as_ref();
    while let SetExpr::Query(query) = body {
        body = &query.body;
    }
    match body {
        SetExpr::Values(values) => values
            .rows
            .iter()
            .all(|row| row.get(position).is_some_and(exact_numeric)),
        SetExpr::Select(select) => match select.projection.get(position) {
            Some(SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. }) => {
                columns.len() == select.projection.len()
                    && select.projection.iter().all(|item| {
                        matches!(
                            item,
                            SelectItem::UnnamedExpr(_) | SelectItem::ExprWithAlias { .. }
                        )
                    })
                    && exact_numeric(expr)
            }
            _ => false,
        },
        _ => false,
    }
}

fn exact_numeric(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Value(value) => matches!(value.value, Value::Number(..)),
        Expr::UnaryOp {
            op: UnaryOperator::Plus | UnaryOperator::Minus,
            expr,
        } => exact_numeric(expr),
        Expr::Cast { data_type, .. } => matches!(
            data_type,
            DataType::SmallInt(_)
                | DataType::Int2(_)
                | DataType::Integer(_)
                | DataType::Int(_)
                | DataType::Int4(_)
                | DataType::BigInt(_)
                | DataType::Int8(_)
                | DataType::Numeric(_)
                | DataType::Decimal(_)
                | DataType::Dec(_)
        ),
        _ => false,
    }
}
