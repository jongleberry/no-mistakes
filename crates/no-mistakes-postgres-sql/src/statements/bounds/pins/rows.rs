//! A row comparison is one comparison for each of its columns.
use crate::idents::unwrap_expr;
use sqlparser::ast::{BinaryOperator, Expr, InTarget};

/// `(a, b) = (x, y)` as `a = x`, `b = y`, and `(a, b) IN ((x, y), …)` as `a IN (x, …)`,
/// `b IN (y, …)`. The second form also matches mixed rows, so it only proves an upper bound.
pub(super) fn by_column(expr: &Expr) -> Option<Vec<Expr>> {
    match expr {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Eq,
            right,
        } => {
            let (left, right) = (row(left)?, row(right)?);
            (left.len() == right.len()).then(|| {
                left.iter()
                    .zip(right)
                    .map(|(left, right)| Expr::BinaryOp {
                        left: Box::new(left.clone()),
                        op: BinaryOperator::Eq,
                        right: Box::new(right.clone()),
                    })
                    .collect()
            })
        }
        Expr::In {
            expr,
            target: InTarget::List(list),
            negated: false,
            global,
        } => {
            let columns = row(expr)?;
            let rows = list
                .iter()
                .map(|value| row(value).filter(|row| row.len() == columns.len()))
                .collect::<Option<Vec<_>>>()?;
            Some(
                columns
                    .iter()
                    .enumerate()
                    .map(|(index, column)| Expr::In {
                        expr: Box::new(column.clone()),
                        target: InTarget::List(rows.iter().map(|row| row[index].clone()).collect()),
                        negated: false,
                        global: *global,
                    })
                    .collect(),
            )
        }
        _ => None,
    }
}

fn row(expr: &Expr) -> Option<&[Expr]> {
    match unwrap_expr(expr) {
        Expr::Tuple(values) => Some(values),
        _ => None,
    }
}
