use crate::catalog::{normalize_expression, parse_postgres_expression};
use sqlparser::ast::{CaseWhen, CastKind, Expr};

mod binary;
mod casts;
mod functions;
use binary::eq_binary;
use casts::{infer_expr_type, is_string_literal_cast, strip_matching_cast, unwrap_nested};
use functions::eq_function;

#[cfg(test)]
mod tests;

pub(in crate::catalog::supplement) fn equivalent_generated_expression<'a>(
    known: &Option<String>,
    supplied: &Option<String>,
    target_type: Option<&str>,
    column_type: impl Fn(&str) -> Option<&'a str>,
) -> bool {
    match (known.as_deref(), supplied.as_deref()) {
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
        (Some(known), Some(supplied)) => {
            if normalize_expression(known) == normalize_expression(supplied) {
                return true;
            }
            let (Some(known_ast), Some(supplied_ast)) = (
                parse_postgres_expression(known),
                parse_postgres_expression(supplied),
            ) else {
                return false;
            };
            let k = unwrap_nested(&known_ast);
            let s = strip_matching_cast(k, unwrap_nested(&supplied_ast), target_type, &|e| {
                infer_expr_type(e, &column_type)
            });
            eq_expr(k, s, &column_type)
        }
    }
}

fn eq_opt<'a>(k: Option<&Expr>, s: Option<&Expr>, cols: &impl Fn(&str) -> Option<&'a str>) -> bool {
    match (k, s) {
        (None, None) => true,
        (Some(k), Some(s)) => eq_expr(k, s, cols),
        _ => false,
    }
}

fn strip_literal_cast<'a>(known: &Expr, supplied: &'a Expr) -> &'a Expr {
    if !matches!(known, Expr::Cast { .. }) {
        if let Expr::Cast {
            kind: CastKind::Cast | CastKind::DoubleColon,
            expr,
            data_type,
            format: None,
        } = supplied
        {
            if is_string_literal_cast(expr, data_type) {
                return unwrap_nested(expr);
            }
        }
    }
    supplied
}

fn eq_case<'a>(
    o1: Option<&Expr>,
    c1: &[CaseWhen],
    e1: Option<&Expr>,
    o2: Option<&Expr>,
    c2: &[CaseWhen],
    e2: Option<&Expr>,
    cols: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    eq_opt(o1, o2, cols)
        && c1.len() == c2.len()
        && c1.iter().zip(c2).all(|(a, b)| {
            eq_expr(&a.condition, &b.condition, cols) && eq_expr(&a.result, &b.result, cols)
        })
        && eq_opt(e1, e2, cols)
}

pub(super) fn eq_expr<'a>(
    known: &Expr,
    supplied: &Expr,
    cols: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    let known = unwrap_nested(known);
    let supplied = strip_literal_cast(known, unwrap_nested(supplied));
    match (known, supplied) {
        (
            Expr::BinaryOp {
                left: l1,
                op: o1,
                right: r1,
            },
            Expr::BinaryOp {
                left: l2,
                op: o2,
                right: r2,
            },
        ) if o1 == o2 => eq_binary(o1, l1, r1, l2, r2, cols),
        (Expr::UnaryOp { op: o1, expr: e1 }, Expr::UnaryOp { op: o2, expr: e2 }) => {
            o1 == o2 && eq_expr(e1, e2, cols)
        }
        (Expr::IsNull(e1), Expr::IsNull(e2))
        | (Expr::IsNotNull(e1), Expr::IsNotNull(e2))
        | (Expr::IsTrue(e1), Expr::IsTrue(e2))
        | (Expr::IsFalse(e1), Expr::IsFalse(e2)) => eq_expr(e1, e2, cols),
        (Expr::Tuple(a), Expr::Tuple(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| eq_expr(x, y, cols))
        }
        (
            Expr::Between {
                expr: e1,
                negated: n1,
                low: l1,
                high: h1,
            },
            Expr::Between {
                expr: e2,
                negated: n2,
                low: l2,
                high: h2,
            },
        ) => n1 == n2 && eq_expr(e1, e2, cols) && eq_expr(l1, l2, cols) && eq_expr(h1, h2, cols),
        (
            Expr::Case {
                operand: o1,
                conditions: c1,
                else_result: e1,
                ..
            },
            Expr::Case {
                operand: o2,
                conditions: c2,
                else_result: e2,
                ..
            },
        ) => eq_case(
            o1.as_deref(),
            c1,
            e1.as_deref(),
            o2.as_deref(),
            c2,
            e2.as_deref(),
            cols,
        ),
        (Expr::Function(f1), Expr::Function(f2)) => eq_function(f1, f2, cols),
        (
            Expr::Cast {
                kind: k1,
                expr: e1,
                data_type: t1,
                format: None,
            },
            Expr::Cast {
                kind: k2,
                expr: e2,
                data_type: t2,
                format: None,
            },
        ) if matches!(k1, CastKind::Cast | CastKind::DoubleColon)
            && matches!(k2, CastKind::Cast | CastKind::DoubleColon) =>
        {
            super::equivalent_type(&normalize_cast_type(t1), &normalize_cast_type(t2))
                && eq_expr(e1, e2, cols)
        }
        _ => {
            normalize_expression(&known.to_string()) == normalize_expression(&supplied.to_string())
        }
    }
}

fn normalize_cast_type(data_type: &sqlparser::ast::DataType) -> String {
    let mut in_quotes = false;
    data_type
        .to_string()
        .chars()
        .map(|ch| {
            if ch == '"' {
                in_quotes = !in_quotes;
                ch
            } else if in_quotes {
                ch
            } else {
                ch.to_ascii_lowercase()
            }
        })
        .collect()
}
