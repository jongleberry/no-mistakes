use crate::catalog::{normalize_expression, parse_postgres_expression};
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{
    ArrayElemTypeDef, BinaryOperator, CastKind, DataType, Expr, FunctionArg, FunctionArgExpr,
    FunctionArgumentList, FunctionArguments, Ident, InTarget,
};

mod casts;
mod functions;
use casts::{
    in_list_literal, is_matching_string_expr, is_text_type, literal_expr, matching_string_column,
    strip_unqualified_string_literal_cast, text_cast_literal, unnest, unwrap_varchar_cast,
    varchar_cast_literal,
};
use functions::is_builtin_text_function;

pub(super) fn matches<'a>(
    left: &str,
    right: &str,
    column_type: impl Fn(&str) -> Option<&'a str>,
) -> bool {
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
        Expr::IsNull(inner) => Expr::IsNull(Box::new(canonicalize(inner, column_type))),
        Expr::IsNotNull(inner) => Expr::IsNotNull(Box::new(canonicalize(inner, column_type))),
        Expr::Function(func) => canonicalize_function(func, column_type),
        other => other.clone(),
    }
}

pub(super) fn wrap_if_binary(expr: Expr) -> Expr {
    if matches!(expr, Expr::BinaryOp { .. }) {
        Expr::Nested(Box::new(expr))
    } else {
        expr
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
        let mut any_string = false;
        let mut new_args = Vec::with_capacity(args.len());
        for arg in args.iter() {
            let next = match arg {
                FunctionArg::Unnamed(FunctionArgExpr::Expr(e)) => {
                    let canon = canonicalize(e, column_type);
                    any_string |= is_matching_string_expr(&canon, column_type);
                    FunctionArg::Unnamed(FunctionArgExpr::Expr(canon))
                }
                other => other.clone(),
            };
            new_args.push(next);
        }
        if any_string {
            for arg in &mut new_args {
                if let FunctionArg::Unnamed(FunctionArgExpr::Expr(e)) = arg {
                    *e = strip_unqualified_string_literal_cast(e.clone());
                }
            }
        }
        *args = new_args;
    }
    Expr::Function(cloned)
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
    Some(Expr::In {
        expr: Box::new(Expr::Identifier(col_ident)),
        target: InTarget::List(values.into_iter().map(literal_expr).collect()),
        negated,
        global: false,
    })
}

fn parse_quantified<'a>(
    left: &Expr,
    right: &Expr,
    negated: bool,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> Option<(Ident, Vec<String>, bool)> {
    if let Expr::Identifier(col) = unnest(left) {
        let ty = column_type(&ident_key(col))?;
        if is_text_type(ty) {
            let Expr::Array(array) = unnest(right) else {
                return None;
            };
            let values = array
                .elem
                .iter()
                .map(text_cast_literal)
                .collect::<Option<_>>()?;
            return Some((col.clone(), values, negated));
        }
    }
    if let Some(Expr::Identifier(col)) = unwrap_varchar_cast(left, column_type) {
        let Expr::Cast {
            kind: CastKind::Cast | CastKind::DoubleColon,
            expr: array_expr,
            data_type: DataType::Array(ArrayElemTypeDef::SquareBracket(elem, None)),
            format: None,
        } = unnest(right)
        else {
            return None;
        };
        if !matches!(elem.as_ref(), DataType::Text) {
            return None;
        }
        let Expr::Array(array) = unnest(array_expr) else {
            return None;
        };
        let values = array
            .elem
            .iter()
            .map(varchar_cast_literal)
            .collect::<Option<_>>()?;
        return Some((col, values, negated));
    }
    None
}
