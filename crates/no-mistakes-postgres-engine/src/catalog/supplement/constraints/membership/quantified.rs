use super::casts::{
    is_text_type, text_cast_literal, unnest, unwrap_varchar_cast, varchar_cast_literal,
};
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{ArrayElemTypeDef, CastKind, DataType, Expr, Ident};

pub(super) fn parse_quantified<'a>(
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
