use super::{record_visible_on, visible_on, Expr, Instance};
use crate::statements::value::{is_placeholder_ident_at, PlaceholderPositions};

// Retain only independent conjuncts. A peer expression can be a
// lateral copy of this same column, even when its qualifier differs.
pub(super) fn nested_conjunct<'a>(
    instance: &mut Instance<'a>,
    expr: &'a Expr,
    positions: PlaceholderPositions<'_>,
) {
    use crate::idents::unwrap_expr;
    use sqlparser::ast::{BinaryOperator, Value};
    let parameter = |e: &Expr| {
        matches!(unwrap_expr(e), Expr::Value(v) if matches!(v.value, Value::Placeholder(_)))
            || matches!(unwrap_expr(e), Expr::Identifier(id) if positions.is_some() && is_placeholder_ident_at(id, positions))
    };
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            op: BinaryOperator::And,
            left,
            right,
        } => {
            nested_conjunct(instance, left, positions);
            nested_conjunct(instance, right, positions);
        }
        Expr::IsNull(_) => record_visible_on(instance, expr),
        Expr::BinaryOp { left, right, .. } if !instance.outer_join_has_column_aliases => {
            let column = if parameter(right) {
                left
            } else if parameter(left) {
                right
            } else {
                return;
            };
            if matches!(unwrap_expr(column), Expr::CompoundIdentifier(parts) if parts.len() == 2) {
                let mut scope = visible_on(instance, expr);
                scope.requires_plain_layout = true;
                instance.extra_on.push(scope);
            }
        }
        _ => {}
    }
}
