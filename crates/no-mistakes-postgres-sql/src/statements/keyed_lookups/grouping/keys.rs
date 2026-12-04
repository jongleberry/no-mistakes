use crate::idents::unwrap_expr;
use sqlparser::ast::Expr;

pub(in crate::statements::keyed_lookups) fn grouping_keys(expressions: &[Expr]) -> Vec<&Expr> {
    let mut keys = Vec::with_capacity(expressions.len());
    for expr in expressions {
        collect_expr(expr, &mut keys);
    }
    keys
}

fn collect_expr<'a>(expr: &'a Expr, keys: &mut Vec<&'a Expr>) {
    let expr = unwrap_expr(expr);
    match expr {
        Expr::Tuple(members) => {
            for member in members {
                collect_expr(member, keys);
            }
        }
        Expr::GroupingSets(sets) | Expr::Rollup(sets) | Expr::Cube(sets) => {
            for member in sets.iter().flatten() {
                collect_expr(member, keys);
            }
        }
        _ => keys.push(expr),
    }
}
