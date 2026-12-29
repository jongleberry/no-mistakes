use crate::idents::unwrap_expr;
use crate::statements::value::{is_placeholder_ident_at, PlaceholderPositions};
use sqlparser::ast::{BinaryOperator as Op, Expr, InTarget, UnaryOperator};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Equality,
    Range,
    Null,
    Contains,
    Array,
    JsonKey,
}

fn stable_time(f: &sqlparser::ast::Function) -> bool {
    use sqlparser::ast::{FunctionArg, FunctionArgExpr, FunctionArguments, Value};
    let Some(name) = crate::idents::catalog_object_name(&f.name) else {
        return false;
    };
    if name == "current_timestamp" {
        return matches!(&f.args, FunctionArguments::None)
            || matches!(&f.args, FunctionArguments::List(list) if matches!(list.args.as_slice(),
            [FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(v)))] if matches!(v.value, Value::Number(..))));
    }
    matches!(
        name.strip_prefix("pg_catalog.").unwrap_or(&name),
        "now" | "transaction_timestamp" | "statement_timestamp"
    ) && matches!(&f.args, FunctionArguments::List(list) if list.args.is_empty())
}

fn bound(expr: &Expr, positions: PlaceholderPositions<'_>) -> bool {
    match unwrap_expr(expr) {
        Expr::Value(_) | Expr::TypedString(_) => true,
        Expr::Cast { expr, .. } => bound(expr, positions),
        Expr::Function(f) => stable_time(f),
        Expr::Interval(interval) => bound(&interval.value, positions),
        Expr::BinaryOp {
            left,
            op: Op::Plus | Op::Minus,
            right,
        } => bound(left, positions) && bound(right, positions),
        Expr::Array(array) => array.elem.iter().all(|v| bound(v, positions)),
        Expr::Identifier(id) => is_placeholder_ident_at(id, positions),
        _ => false,
    }
}

pub(super) fn constant(expr: &Expr) -> bool {
    matches!(expr, Expr::BinaryOp {left, right, op: Op::Eq | Op::Lt | Op::LtEq | Op::Gt | Op::GtEq}
        if bound(left,None) && bound(right,None))
}

fn simple(expr: &Expr) -> bool {
    matches!(unwrap_expr(expr), Expr::Identifier(_))
}

pub(super) fn classify<'a>(
    expr: &'a Expr,
    positions: PlaceholderPositions<'_>,
) -> Option<(&'a Expr, Kind)> {
    use Kind::{Array, Contains, Equality, JsonKey, Null, Range};
    let value = |e: &Expr| bound(e, positions);
    match expr {
        Expr::BinaryOp {
            left,
            op: op @ (Op::Eq | Op::Lt | Op::LtEq | Op::Gt | Op::GtEq),
            right,
        } => {
            let kind = if *op == Op::Eq { Equality } else { Range };
            match (value(left), value(right)) {
                (true, false) => Some((right, kind)),
                (false, true) => Some((left, kind)),
                _ => None,
            }
        }
        Expr::BinaryOp { left, op, right } if value(right) => {
            let kind = match op {
                Op::AtArrow => Contains,
                Op::PGOverlap | Op::ArrowAt => Array,
                Op::Question | Op::QuestionAnd | Op::QuestionPipe => JsonKey,
                _ => return None,
            };
            Some((left, kind))
        }
        Expr::AnyOp {
            left,
            compare_op: Op::Eq,
            right,
            ..
        } if value(right) => Some((left, Equality)),
        Expr::In {
            expr,
            target: InTarget::List(list),
            negated: false,
            ..
        } if list.iter().all(value) => Some((expr, Equality)),
        Expr::Between {
            expr,
            low,
            high,
            negated: false,
        } if value(low) && value(high) => Some((expr, Range)),
        Expr::IsNull(e) | Expr::IsNotNull(e)
            if simple(e) || matches!(unwrap_expr(e), Expr::Function(_) | Expr::Cast { .. }) =>
        {
            Some((e, Null))
        }
        Expr::IsTrue(e)
        | Expr::IsFalse(e)
        | Expr::UnaryOp {
            op: UnaryOperator::Not,
            expr: e,
        } if simple(e) => Some((e, Equality)),
        Expr::Identifier(id) if !is_placeholder_ident_at(id, positions) => Some((expr, Equality)),
        _ => None,
    }
}
