//! Redundant-parenthesis removal for boolean `AND`/`OR` chains.
//!
//! `pg_get_expr` wraps every conjunct, `((a IS NULL) AND (b IS NOT NULL))`, while hand-written
//! predicates do not. Parentheses are dropped only where precedence makes them redundant, so
//! `(a OR b) AND c` never collapses into `a OR b AND c`. Operand order is preserved.
use sqlparser::ast::{BinaryOperator, Expr};

pub(super) fn strip_redundant_nesting(expression: Expr) -> Expr {
    let expression = unwrap_nested(expression);
    match expression {
        Expr::BinaryOp { left, op, right } if is_boolean_chain(&op) => {
            let left = Box::new(operand(*left, &op));
            let right = Box::new(operand(*right, &op));
            Expr::BinaryOp { left, op, right }
        }
        Expr::BinaryOp { left, op, right } if is_comparison(&op) => Expr::BinaryOp {
            left: Box::new(strip_comparison_operand(*left)),
            op,
            right: Box::new(strip_comparison_operand(*right)),
        },
        Expr::IsDistinctFrom(left, right) => Expr::IsDistinctFrom(
            Box::new(strip_comparison_operand(*left)),
            Box::new(strip_comparison_operand(*right)),
        ),
        Expr::IsNotDistinctFrom(left, right) => Expr::IsNotDistinctFrom(
            Box::new(strip_comparison_operand(*left)),
            Box::new(strip_comparison_operand(*right)),
        ),
        Expr::Cast {
            kind,
            expr,
            data_type,
            format,
        } => Expr::Cast {
            kind,
            expr: Box::new(strip_cast_target(*expr)),
            data_type,
            format,
        },
        other => other,
    }
}

fn strip_comparison_operand(expression: Expr) -> Expr {
    match expression {
        Expr::Nested(inner) => match strip_redundant_nesting(*inner) {
            atomic @ (Expr::Value(_)
            | Expr::Identifier(_)
            | Expr::CompoundIdentifier(_)
            | Expr::Cast { .. }) => atomic,
            other => Expr::Nested(Box::new(other)),
        },
        other => strip_redundant_nesting(other),
    }
}

fn strip_cast_target(expression: Expr) -> Expr {
    match expression {
        Expr::Nested(inner) => match unwrap_nested(*inner) {
            atomic @ (Expr::Value(_) | Expr::Identifier(_) | Expr::CompoundIdentifier(_)) => atomic,
            other => Expr::Nested(Box::new(other)),
        },
        other => other,
    }
}

pub(super) fn is_comparison(op: &BinaryOperator) -> bool {
    matches!(
        op,
        BinaryOperator::Eq
            | BinaryOperator::NotEq
            | BinaryOperator::Lt
            | BinaryOperator::LtEq
            | BinaryOperator::Gt
            | BinaryOperator::GtEq
    )
}

fn operand(expression: Expr, parent: &BinaryOperator) -> Expr {
    let inner = strip_redundant_nesting(expression);
    // Only an `OR` nested under `AND` changes meaning without its parentheses.
    match (&inner, parent) {
        (
            Expr::BinaryOp {
                op: BinaryOperator::Or,
                ..
            },
            BinaryOperator::And,
        ) => Expr::Nested(Box::new(inner)),
        _ => inner,
    }
}

fn is_boolean_chain(op: &BinaryOperator) -> bool {
    matches!(op, BinaryOperator::And | BinaryOperator::Or)
}

fn unwrap_nested(mut expression: Expr) -> Expr {
    while let Expr::Nested(inner) = expression {
        expression = *inner;
    }
    expression
}
