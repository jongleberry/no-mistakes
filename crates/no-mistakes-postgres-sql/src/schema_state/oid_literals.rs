use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    DataType, Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName,
    ValueWithSpan,
};

pub(crate) fn literal<'a>(expression: &'a Expr, type_name: &str) -> Option<&'a ValueWithSpan> {
    match expression {
        Expr::Cast {
            expr, data_type, ..
        } if named_type(data_type, type_name) => value(expr),
        Expr::TypedString(typed) if named_type(&typed.data_type, type_name) => Some(&typed.value),
        Expr::Function(call) if catalog_name(&call.name, type_name) => {
            value(single_argument(call)?)
        }
        _ => None,
    }
}

pub(super) fn single_argument(call: &Function) -> Option<&Expr> {
    let FunctionArguments::List(args) = &call.args else {
        return None;
    };
    let [FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))] = args.args.as_slice() else {
        return None;
    };
    args.clauses.is_empty().then_some(expr)
}

fn value(expr: &Expr) -> Option<&ValueWithSpan> {
    match unwrap_expr(expr) {
        Expr::Value(value) => Some(value),
        _ => None,
    }
}

fn named_type(data_type: &DataType, type_name: &str) -> bool {
    match data_type {
        DataType::Regclass => type_name == "regclass",
        DataType::Custom(name, modifiers) if modifiers.is_empty() => match name.0.as_slice() {
            [name] => name
                .as_ident()
                .is_some_and(|name| ident_key(name) == type_name),
            _ => catalog_name(name, type_name),
        },
        _ => false,
    }
}

fn catalog_name(name: &ObjectName, expected: &str) -> bool {
    let [schema, name] = name.0.as_slice() else {
        return false;
    };
    schema
        .as_ident()
        .is_some_and(|schema| ident_key(schema) == "pg_catalog")
        && name
            .as_ident()
            .is_some_and(|name| ident_key(name) == expected)
}
pub(super) fn regtype_literal(node: &sqlparser::ast::Expr) -> Option<sqlparser::ast::DataType> {
    use sqlparser::ast::DataType;
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::parser::Parser;
    use sqlparser::tokenizer::Token;

    let value = crate::schema_state::oid_literals::literal(node, "regtype")?;
    let text = value.clone().into_string()?;
    let mut parser = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(&text)
        .ok()?;
    let data_type = parser.parse_data_type().ok()?;
    let mut element = &data_type;
    while let Some(nested) = crate::schema_state::pg_type::array_element(element) {
        element = nested;
    }
    (matches!(element, DataType::Custom(..)) && parser.peek_token().token == Token::EOF)
        .then_some(data_type)
}

pub(super) fn routine_name(value: &ValueWithSpan) -> Option<(super::SqlQualifiedName, bool)> {
    parse_routine_name(value, true)
}

pub(super) fn regproc_name(value: &ValueWithSpan) -> Option<super::SqlQualifiedName> {
    parse_routine_name(value, false).map(|(name, _)| name)
}

pub(super) fn explicitly_catalog_qualified(expression: &Expr, type_name: &str) -> bool {
    match expression {
        Expr::Cast { data_type, .. } => qualified_type(data_type, type_name),
        Expr::TypedString(typed) => qualified_type(&typed.data_type, type_name),
        Expr::Function(call) => catalog_name(&call.name, type_name),
        _ => false,
    }
}

fn qualified_type(data_type: &DataType, type_name: &str) -> bool {
    matches!(data_type, DataType::Custom(name, _) if catalog_name(name, type_name))
}

fn parse_routine_name(
    value: &ValueWithSpan,
    signature: bool,
) -> Option<(super::SqlQualifiedName, bool)> {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::parser::Parser;
    use sqlparser::tokenizer::Token;

    let text = value.clone().into_string()?;
    let mut parser = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(&text)
        .ok()?;
    let name = parser.parse_object_name(false).ok()?;
    let zero_args = if signature {
        parser.expect_token(&Token::LParen).ok()?;
        parser.consume_token(&Token::RParen) && parser.peek_token().token == Token::EOF
    } else {
        if parser.peek_token().token != Token::EOF {
            return None;
        }
        false
    };
    let (schema, name) = match name.0.as_slice() {
        [name] => (None, ident_key(name.as_ident()?)),
        [schema, name] => (
            Some(ident_key(schema.as_ident()?)),
            ident_key(name.as_ident()?),
        ),
        _ => return None,
    };
    Some((super::SqlQualifiedName { schema, name }, zero_args))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "oid_literals_tests.rs"]
mod tests;
