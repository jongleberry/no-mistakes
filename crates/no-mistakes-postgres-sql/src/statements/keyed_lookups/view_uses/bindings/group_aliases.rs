use super::Scope;
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, GroupByExpr};

pub(super) fn collect(group_by: &GroupByExpr, scope: &mut Scope) {
    if let GroupByExpr::Expressions(expressions, _) = group_by {
        for expr in expressions {
            collect_expr(expr, scope);
        }
    }
}

fn collect_expr(expr: &Expr, scope: &mut Scope) {
    let expr = unwrap_expr(expr);
    match expr {
        Expr::Identifier(ident) if scope.output_aliases.contains(&ident_key(ident)) => {
            scope.group_names.insert(std::ptr::from_ref(expr));
        }
        Expr::Tuple(members) => {
            for member in members {
                collect_expr(member, scope);
            }
        }
        Expr::GroupingSets(sets) | Expr::Rollup(sets) | Expr::Cube(sets) => {
            for member in sets.iter().flatten() {
                collect_expr(member, scope);
            }
        }
        _ => {}
    }
}
