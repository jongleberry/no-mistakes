use crate::catalog::{normalize_expression, parse_postgres_expression};
use sqlparser::ast::{
    BinaryOperator, Expr, FunctionArg, FunctionArgExpr, FunctionArgumentList, FunctionArguments,
    InTarget,
};

mod casts;
pub(in crate::catalog::supplement) use casts::is_varchar_type;
pub(in crate::catalog) use casts::unwrap_varchar_cast;
mod functions;
mod quantified;
use casts::{
    in_list_literal, is_matching_string_expr, literal_expr, matching_string_column,
    strip_unqualified_string_literal_cast, unnest,
};
use functions::{is_builtin_text_function, wrap_if_binary};
use quantified::parse_quantified;

pub(super) fn matches<'a>(
    left: &str,
    right: &str,
    overloaded: bool,
    same_path: bool,
    column_type: impl Fn(&str) -> Option<&'a str>,
) -> bool {
    if overloaded && same_path {
        // Accept the exact varchar reprint without treating a text cast as equivalent.
        let varchar = |name: &str| {
            column_type(name)
                .filter(|ty| is_varchar_type(ty))
                .map(|ty| (ty, true))
        };
        let normalize = |expr| {
            crate::catalog::expressions::normalize_with_membership(
                expr,
                &varchar,
                &Default::default(),
                |node| {
                    // Only a bare column selects the varchar overload. Preserve explicit casts.
                    if !matches!(node, Expr::In { expr, target: InTarget::List(items), .. }
                        if items.len() == 1 && matches!(unnest(expr), Expr::Identifier(_)))
                    {
                        return;
                    }
                    if let Some(canon) =
                        canonicalize_membership(node, &|name| varchar(name).map(|(ty, _)| ty))
                    {
                        *node = canon;
                    }
                },
            )
        };
        if normalize(left) == normalize(right) {
            return true;
        }
    }
    let column_type =
        |name: &str| column_type(name).filter(|ty| !overloaded || !is_varchar_type(ty));
    let (Some(left), Some(right)) = (
        parse_postgres_expression(left),
        parse_postgres_expression(right),
    ) else {
        return false;
    };
    let left_canon = canonicalize(&left, &column_type);
    let right_canon = canonicalize(&right, &column_type);
    normalize_expression(&left_canon.to_string()) == normalize_expression(&right_canon.to_string())
}

fn canonicalize<'a>(expr: &Expr, column_type: &impl Fn(&str) -> Option<&'a str>) -> Expr {
    let expr = unnest(expr);
    if let Some(in_expr) = canonicalize_membership(expr, column_type) {
        return in_expr;
    }
    if let Some(col_expr) = unwrap_varchar_cast(expr, column_type) {
        return col_expr;
    }
    match expr {
        Expr::BinaryOp { left, op, right } => {
            let mut left = canonicalize(left, column_type);
            let mut right = canonicalize(right, column_type);
            let left_str = is_matching_string_expr(&left, column_type);
            let right_str = is_matching_string_expr(&right, column_type);
            if left_str {
                right = strip_unqualified_string_literal_cast(right);
            }
            if right_str {
                left = strip_unqualified_string_literal_cast(left);
            }
            Expr::BinaryOp {
                left: Box::new(wrap_if_binary(left)),
                op: op.clone(),
                right: Box::new(wrap_if_binary(right)),
            }
        }
        Expr::UnaryOp { op, expr } => Expr::UnaryOp {
            op: *op,
            expr: Box::new(wrap_if_binary(canonicalize(expr, column_type))),
        },
        Expr::IsNull(inner) => {
            Expr::IsNull(Box::new(wrap_if_binary(canonicalize(inner, column_type))))
        }
        Expr::IsNotNull(inner) => {
            Expr::IsNotNull(Box::new(wrap_if_binary(canonicalize(inner, column_type))))
        }
        Expr::Function(func) => canonicalize_function(func, column_type),
        other => other.clone(),
    }
}

fn canonicalize_function<'a>(
    func: &sqlparser::ast::Function,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> Expr {
    if !is_builtin_text_function(func) {
        return functions::strip_custom_function_parens(func);
    }
    let mut cloned = func.clone();
    if let FunctionArguments::List(FunctionArgumentList { args, .. }) = &mut cloned.args {
        canonicalize_fn_args(args, column_type);
    }
    Expr::Function(cloned)
}

fn canonicalize_fn_args<'a>(
    args: &mut [FunctionArg],
    column_type: &impl Fn(&str) -> Option<&'a str>,
) {
    let mut any_string = false;
    for arg in args.iter_mut() {
        if let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg {
            let canon = canonicalize(expr, column_type);
            any_string |= is_matching_string_expr(&canon, column_type);
            *expr = canon;
        }
    }
    if any_string {
        for arg in args {
            if let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg {
                *expr = strip_unqualified_string_literal_cast(expr.clone());
            }
        }
    }
}

fn canonicalize_membership<'a>(
    expr: &Expr,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> Option<Expr> {
    let (col_ident, values, negated) = match expr {
        Expr::In {
            expr,
            target: InTarget::List(list),
            negated,
            global: false,
        } => {
            let (col_ident, ty) = matching_string_column(expr, column_type)?;
            let values = list
                .iter()
                .map(|item| in_list_literal(item, ty))
                .collect::<Option<Vec<_>>>()?;
            (col_ident, values, *negated)
        }
        Expr::AnyOp {
            left,
            compare_op: BinaryOperator::Eq,
            right,
            ..
        } => parse_quantified(left, right, false, column_type)?,
        Expr::AllOp {
            left,
            compare_op: BinaryOperator::NotEq,
            right,
            ..
        } => parse_quantified(left, right, true, column_type)?,
        _ => return None,
    };
    if values.len() == 1 {
        let value = values.into_iter().next().expect("single value");
        return Some(Expr::BinaryOp {
            left: Box::new(Expr::Identifier(col_ident)),
            op: if negated {
                BinaryOperator::NotEq
            } else {
                BinaryOperator::Eq
            },
            right: Box::new(literal_expr(value)),
        });
    }
    Some(Expr::In {
        expr: Box::new(Expr::Identifier(col_ident)),
        target: InTarget::List(values.into_iter().map(literal_expr).collect()),
        negated,
        global: false,
    })
}
