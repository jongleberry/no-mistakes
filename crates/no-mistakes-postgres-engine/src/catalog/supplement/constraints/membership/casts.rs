use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{CastKind, DataType, Expr, Ident, Value, ValueWithSpan};

pub(super) fn is_text_type(ty: &str) -> bool {
    ty == "text"
}

pub(in crate::catalog::supplement) fn is_varchar_type(ty: &str) -> bool {
    !ty.contains('[')
        && (ty == "character varying"
            || ty.starts_with("character varying(")
            || ty == "varchar"
            || ty.starts_with("varchar("))
}

pub(super) fn is_string_type(ty: &str) -> bool {
    is_text_type(ty) || is_varchar_type(ty)
}

pub(super) fn matching_string_column<'a>(
    expr: &Expr,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> Option<(Ident, &'a str)> {
    if let Expr::Identifier(col) = unnest(expr) {
        let ty = column_type(&ident_key(col))?;
        return is_string_type(ty).then_some((col.clone(), ty));
    }
    if let Some(Expr::Identifier(col)) = unwrap_varchar_cast(expr, column_type) {
        let ty = column_type(&ident_key(&col))?;
        return Some((col, ty));
    }
    None
}

pub(in crate::catalog) fn unwrap_varchar_cast<'a>(
    expr: &Expr,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> Option<Expr> {
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type: DataType::Text,
        format: None,
    } = unnest(expr)
    else {
        return None;
    };
    let Expr::Identifier(col) = unnest(expr) else {
        return None;
    };
    let ty = column_type(&ident_key(col))?;
    is_varchar_type(ty).then(|| Expr::Identifier(col.clone()))
}

pub(super) fn is_matching_string_expr<'a>(
    expr: &Expr,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    match unnest(expr) {
        Expr::Identifier(col) => column_type(&ident_key(col)).is_some_and(is_string_type),
        Expr::BinaryOp {
            op: sqlparser::ast::BinaryOperator::StringConcat,
            left,
            right,
        } => {
            is_matching_string_expr(left, column_type)
                || is_matching_string_expr(right, column_type)
        }
        Expr::Function(func) => super::functions::is_string_function(func, column_type),
        other => unwrap_varchar_cast(other, column_type).is_some(),
    }
}

pub(super) fn strip_unqualified_string_literal_cast(expr: Expr) -> Expr {
    if let Some(value) = text_cast_literal(&expr).or_else(|| varchar_cast_literal(&expr)) {
        return literal_expr(value);
    }
    expr
}

pub(super) fn in_list_literal(expr: &Expr, ty: &str) -> Option<String> {
    if let Some(value) = string_literal(expr) {
        return Some(value);
    }
    if is_text_type(ty) {
        return text_cast_literal(expr);
    }
    if is_varchar_type(ty) {
        return varchar_cast_literal(expr);
    }
    None
}

pub(super) fn text_cast_literal(expression: &Expr) -> Option<String> {
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type: DataType::Text,
        format: None,
    } = unnest(expression)
    else {
        return None;
    };
    string_literal(expr)
}

pub(super) fn varchar_cast_literal(expression: &Expr) -> Option<String> {
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type: DataType::CharacterVarying(None) | DataType::Varchar(None),
        format: None,
    } = unnest(expression)
    else {
        return None;
    };
    string_literal(expr)
}

pub(super) fn string_literal(expression: &Expr) -> Option<String> {
    let Expr::Value(value) = unnest(expression) else {
        return None;
    };
    let Value::SingleQuotedString(value) = &value.value else {
        return None;
    };
    Some(value.clone())
}

pub(super) fn literal_expr(value: String) -> Expr {
    Expr::Value(ValueWithSpan::from(Value::SingleQuotedString(value)))
}

pub(super) fn unnest(mut expression: &Expr) -> &Expr {
    while let Expr::Nested(inner) = expression {
        expression = inner;
    }
    expression
}
