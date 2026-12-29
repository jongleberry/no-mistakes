//! Compare parsed catalog expressions with unqualified statement facts.
//! Restrict coercions to the column's type. A narrowing cast can change a key.
use super::CatalogTable;
use no_mistakes_postgres_sql::{
    canonical_bound_expr,
    erased_visit_fn::{visit_expressions, visit_expressions_mut},
};
use sqlparser::ast::{BinaryOperator as Op, Expr, InTarget, Value};
use std::ops::ControlFlow;

fn column_type<'a>(table: &'a CatalogTable, expr: &Expr) -> Option<&'a str> {
    let Expr::Identifier(id) = expr else {
        return None;
    };
    table
        .columns
        .iter()
        .find(|c| c.name == id.value)
        .map(|c| c.data_type.as_str())
}

fn textual(ty: &str) -> bool {
    matches!(
        ty.split('(').next(),
        Some("text" | "character varying" | "varchar")
    )
}

fn normalize(table: &CatalogTable, expr: &Expr) -> Expr {
    let mut expr = canonical_bound_expr(expr);
    let _: ControlFlow<()> = visit_expressions_mut(&mut expr, |node| {
        if let Expr::Cast {
            expr, data_type, ..
        } = node
        {
            if data_type.to_string().eq_ignore_ascii_case("text")
                && column_type(table, expr).is_some_and(textual)
            {
                *node = *expr.clone();
            }
        }
        ControlFlow::Continue(())
    });
    expr
}

fn literal<'a>(value: &'a Expr, ty: &str) -> Option<&'a str> {
    let value = if let Expr::Cast {
        expr, data_type, ..
    } = value
    {
        let cast = data_type.to_string();
        if cast != ty
            && !(textual(ty)
                && matches!(
                    cast.to_ascii_lowercase().as_str(),
                    "text" | "character varying" | "varchar"
                ))
        {
            return None;
        }
        expr.as_ref()
    } else {
        value
    };
    let Expr::Value(v) = value else { return None };
    match &v.value {
        Value::SingleQuotedString(s) => Some(s),
        _ => None,
    }
}

fn values<'a>(table: &CatalogTable, expr: &'a Expr) -> Option<(&'a Expr, Vec<&'a str>)> {
    let (column, list) = match expr {
        Expr::BinaryOp {
            left,
            op: Op::Eq,
            right,
        } => {
            let (column, value) = if matches!(**left, Expr::Identifier(_)) {
                (left, right)
            } else {
                (right, left)
            };
            (column, std::slice::from_ref(value.as_ref()))
        }
        Expr::In {
            expr,
            target: InTarget::List(list),
            negated: false,
            ..
        } => (expr, list.as_slice()),
        Expr::AnyOp {
            left,
            compare_op: Op::Eq,
            right,
            ..
        } => {
            let array = match right.as_ref() {
                Expr::Cast {
                    expr, data_type, ..
                } if data_type.to_string().eq_ignore_ascii_case("text[]")
                    && column_type(table, left).is_some_and(textual) =>
                {
                    expr.as_ref()
                }
                other => other,
            };
            let Expr::Array(array) = array else {
                return None;
            };
            (left, array.elem.as_slice())
        }
        _ => return None,
    };
    let ty = column_type(table, column)?;
    let items = list
        .iter()
        .map(|item| literal(item, ty))
        .collect::<Option<Vec<_>>>()?;
    Some((column, items))
}

fn columns(expr: &Expr) -> Vec<String> {
    let mut names = Vec::new();
    let _: ControlFlow<()> = visit_expressions(expr, |node| {
        if let Expr::Identifier(id) = node {
            names.push(id.value.clone());
        }
        ControlFlow::Continue(())
    });
    names
}

pub(super) fn matches_any(table: &CatalogTable, term: &Expr, conditions: &[Expr]) -> Option<bool> {
    let term = normalize(table, term);
    let names = columns(&term);
    let mut result = Some(false);
    for condition in conditions {
        let condition = normalize(table, condition);
        if term == condition {
            return Some(true);
        }
        if let (Some((key, allowed)), Some((column, items))) =
            (values(table, &term), values(table, &condition))
        {
            // Every value allowed by the query must satisfy the index predicate.
            if key == column && !items.is_empty() && items.iter().all(|item| allowed.contains(item))
            {
                return Some(true);
            }
        } else if columns(&condition).iter().any(|c| names.contains(c)) {
            // A parameter or another expression on the same column might imply the term.
            result = None;
        }
    }
    result
}
