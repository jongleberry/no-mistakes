use super::Scope;
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, GroupByExpr};

pub(super) fn collect(group_by: &GroupByExpr, scope: &mut Scope) {
    if let GroupByExpr::Expressions(expressions, _) = group_by {
        for expr in grouping_keys(expressions) {
            if matches!(expr, Expr::Identifier(ident) if scope.output_aliases.contains(&ident_key(ident)))
            {
                scope.group_names.insert(std::ptr::from_ref(expr));
            }
        }
    }
}

pub(super) fn grouping_keys(expressions: &[Expr]) -> Vec<&Expr> {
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
