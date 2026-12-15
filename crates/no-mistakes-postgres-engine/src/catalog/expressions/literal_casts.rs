use no_mistakes_postgres_sql::{
    erased_visit_fn::visit_expressions_mut, idents::ident_key, schema_state::format_function_type,
    separate_trailing_sign_operators,
};
use sqlparser::{
    ast::{CastKind, DataType, Expr, UnaryOperator, Value},
    dialect::PostgreSqlDialect,
    parser::Parser,
    tokenizer::Token,
};
use std::ops::ControlFlow;

pub(crate) fn normalize_predicate_expression<'a>(
    expression: &str,
    column_type: &impl Fn(&str) -> Option<(&'a str, bool)>,
    catalog_numeric_aliases: &std::collections::BTreeSet<String>,
) -> String {
    normalize_with_membership(expression, column_type, catalog_numeric_aliases, |_| {})
}

pub(crate) fn normalize_with_membership<'a>(
    expression: &str,
    column_type: &impl Fn(&str) -> Option<(&'a str, bool)>,
    catalog_numeric_aliases: &std::collections::BTreeSet<String>,
    membership: impl Fn(&mut Expr),
) -> String {
    let separated = separate_trailing_sign_operators(expression);
    let Some(expression) = super::parse_postgres_expression(&separated) else {
        return super::normalize_sql_display(&separated);
    };
    let mut expression = super::super::nesting::strip_redundant_nesting(expression);
    let _ = visit_expressions_mut(&mut expression, |node| {
        membership(node);
        normalize_negated_distinct(node);
        let (left, right) = match node {
            Expr::BinaryOp { left, op, right } if super::super::nesting::is_comparison(op) => {
                (left, right)
            }
            Expr::IsDistinctFrom(left, right) | Expr::IsNotDistinctFrom(left, right) => {
                (left, right)
            }
            _ => return ControlFlow::<()>::Continue(()),
        };
        strip_literal_cast(left, right, column_type, catalog_numeric_aliases);
        strip_literal_cast(right, left, column_type, catalog_numeric_aliases);
        ControlFlow::Continue(())
    });
    super::normalize_sql_display(&expression.to_string())
}

// pg_get_expr renders IS NOT DISTINCT FROM as a negated comparison.
fn normalize_negated_distinct(node: &mut Expr) {
    let Expr::UnaryOp {
        op: UnaryOperator::Not,
        expr,
    } = node
    else {
        return;
    };
    let Expr::Nested(inner) = expr.as_ref() else {
        return;
    };
    if let Expr::IsDistinctFrom(left, right) = inner.as_ref() {
        *node = Expr::IsNotDistinctFrom(left.clone(), right.clone());
    }
}

fn strip_literal_cast<'a>(
    operand: &mut Expr,
    other: &mut Expr,
    column_type: &impl Fn(&str) -> Option<(&'a str, bool)>,
    catalog_numeric_aliases: &std::collections::BTreeSet<String>,
) {
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type,
        format: None,
    } = operand
    else {
        return;
    };
    // PostgreSQL resolves an unknown string literal in a comparison to its
    // other operand's type. Preserve typed literals and narrowing typmods.
    if !matches!(expr.as_ref(), Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_)))
    {
        return;
    }
    if matches!(data_type, DataType::Text) {
        if let Some(column) = crate::catalog::supplement::unwrap_varchar_cast(other, &|name| {
            let (ty, overloaded) = column_type(name)?;
            (!overloaded).then_some(ty)
        }) {
            *other = column;
            *operand = std::mem::replace(expr.as_mut(), Expr::Value(Value::Null.into()));
            return;
        }
    }
    let Expr::Identifier(column) = other else {
        return;
    };
    let cast_type = data_type.to_string();
    if !cast_type.contains('(')
        && column_type(&ident_key(column)).is_some_and(|(expected, _)| {
            cast_matches_column(data_type, &cast_type, expected, catalog_numeric_aliases)
        })
    {
        *operand = std::mem::replace(expr.as_mut(), Expr::Value(Value::Null.into()));
    }
}

fn cast_matches_column(
    cast: &DataType,
    rendered: &str,
    column_type: &str,
    catalog_numeric_aliases: &std::collections::BTreeSet<String>,
) -> bool {
    if matches!(
        cast,
        DataType::CharacterVarying(None) | DataType::Varchar(None)
    ) {
        return matches!(
            parse_column_type(column_type),
            Some(DataType::CharacterVarying(_) | DataType::Varchar(_))
        );
    }
    // bpchar is unbounded, whereas a bare CHARACTER cast truncates to one character.
    if rendered.eq_ignore_ascii_case("bpchar")
        && matches!(
            parse_column_type(column_type),
            Some(DataType::Character(_) | DataType::Char(_))
        )
    {
        return true;
    }
    // Only built-in numeric syntax has a canonical alias here. A quoted
    // identifier or schema-qualified application type retains its identity.
    if matches!(
        cast,
        DataType::Int8(_) | DataType::Int4(_) | DataType::Float8
    ) {
        return catalog_numeric_aliases.contains(&rendered.to_ascii_lowercase())
            && format_function_type(cast) == column_type;
    }
    if matches!(cast, DataType::Numeric(_)) {
        return matches!(parse_column_type(column_type), Some(DataType::Numeric(_)));
    }
    if !matches!(cast, DataType::Timestamp(_, _) | DataType::Time(_, _)) {
        return super::normalize_sql_display(rendered) == super::normalize_sql_display(column_type);
    }
    // Temporal column precision does not coerce the literal in a comparison.
    // The cast being considered for removal must itself have no explicit precision.
    parse_column_type(column_type).is_some_and(|column| {
        matches!(column, DataType::Timestamp(_, _) | DataType::Time(_, _))
            && format_function_type(cast) == format_function_type(&column)
    })
}

fn parse_column_type(rendered: &str) -> Option<DataType> {
    let mut parser = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(rendered)
        .ok()?;
    let data_type = parser.parse_data_type().ok()?;
    (parser.peek_token().token == Token::EOF).then_some(data_type)
}
