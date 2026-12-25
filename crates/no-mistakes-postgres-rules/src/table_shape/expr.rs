use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::CatalogColumn;
use no_mistakes_postgres_sql::idents::ident_key;
use no_mistakes_postgres_sql::separate_trailing_sign_operators;
use sqlparser::ast::{
    CastKind, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName, ObjectNamePart,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CompiledFunctionName {
    schema: Option<String>,
    name: String,
    display: String,
}

impl CompiledFunctionName {
    pub(super) fn display(&self) -> &str {
        &self.display
    }
}

pub(super) fn parse_configured_function(option: &str, raw: &str) -> Result<CompiledFunctionName> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("{RULE_ID} option {option}: required");
    }
    let dialect = PostgreSqlDialect {};
    let mut parser = Parser::new(&dialect)
        .try_with_sql(trimmed)
        .map_err(|error| {
            anyhow::anyhow!("{RULE_ID} option {option}: invalid function name {raw}: {error}")
        })?;
    let object_name = parser.parse_object_name(false).map_err(|error| {
        anyhow::anyhow!("{RULE_ID} option {option}: invalid function name {raw}: {error}")
    })?;
    parser.expect_token(&Token::EOF).map_err(|error| {
        anyhow::anyhow!("{RULE_ID} option {option}: invalid function name {raw}: {error}")
    })?;
    let (schema, name) = object_name_parts(&object_name).ok_or_else(|| {
        anyhow::anyhow!(
            "{RULE_ID} option {option}: expected an unqualified or schema-qualified function name, got {raw}"
        )
    })?;
    Ok(CompiledFunctionName {
        schema,
        name,
        display: trimmed.to_string(),
    })
}

pub(super) fn parse_column_expression(raw: &str) -> Result<Expr, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("empty expression".to_string());
    }
    let separated = separate_trailing_sign_operators(trimmed);
    let dialect = PostgreSqlDialect {};
    let mut parser = Parser::new(&dialect)
        .try_with_sql(&separated)
        .map_err(|error| error.to_string())?;
    let expr = parser.parse_expr().map_err(|error| error.to_string())?;
    parser
        .expect_token(&Token::EOF)
        .map_err(|error| error.to_string())?;
    Ok(expr)
}

pub(super) fn is_generated_column(column: &CatalogColumn) -> bool {
    column.generated.is_some() || column.generated_expression.is_some()
}

pub(super) fn expr_calls_function(expr: &Expr, expected: &CompiledFunctionName) -> bool {
    let Expr::Function(func) = unwrap_parens_and_casts(expr) else {
        return false;
    };
    if !is_plain_scalar_call(func) {
        return false;
    }
    let args_ok = match &func.args {
        FunctionArguments::None => true,
        FunctionArguments::List(list) => {
            list.duplicate_treatment.is_none() && list.clauses.is_empty()
        }
        FunctionArguments::Subquery(_) => false,
    };
    args_ok && function_name_matches(&func.name, expected)
}

pub(super) fn expr_is_generated_from(
    expr: &Expr,
    expected_fn: &CompiledFunctionName,
    expected_column: &str,
) -> bool {
    let Expr::Function(func) = unwrap_parens_and_casts(expr) else {
        return false;
    };
    if !is_plain_scalar_call(func) || !function_name_matches(&func.name, expected_fn) {
        return false;
    }
    let FunctionArguments::List(list) = &func.args else {
        return false;
    };
    if list.duplicate_treatment.is_some() || !list.clauses.is_empty() || list.args.len() != 1 {
        return false;
    }
    let FunctionArg::Unnamed(FunctionArgExpr::Expr(arg)) = &list.args[0] else {
        return false;
    };
    matches!(
        unwrap_parens_and_casts(arg),
        Expr::Identifier(ident) if ident_key(ident) == expected_column
    )
}

fn unwrap_parens_and_casts(mut expr: &Expr) -> &Expr {
    loop {
        match expr {
            Expr::Nested(inner) => expr = inner,
            Expr::Cast {
                kind: CastKind::Cast | CastKind::DoubleColon,
                expr: inner,
                format: None,
                ..
            } => expr = inner,
            _ => return expr,
        }
    }
}

fn is_plain_scalar_call(func: &sqlparser::ast::Function) -> bool {
    func.filter.is_none()
        && func.over.is_none()
        && func.within_group.is_empty()
        && func.null_treatment.is_none()
}

fn function_name_matches(actual: &ObjectName, expected: &CompiledFunctionName) -> bool {
    let Some((actual_schema, actual_name)) = object_name_parts(actual) else {
        return false;
    };
    if actual_name != expected.name {
        return false;
    }
    match &expected.schema {
        Some(expected_schema) => actual_schema.as_deref() == Some(expected_schema.as_str()),
        None => true,
    }
}

fn object_name_parts(name: &ObjectName) -> Option<(Option<String>, String)> {
    match name.0.as_slice() {
        [ObjectNamePart::Identifier(function)] => Some((None, ident_key(function))),
        [ObjectNamePart::Identifier(schema), ObjectNamePart::Identifier(function)] => {
            Some((Some(ident_key(schema)), ident_key(function)))
        }
        _ => None,
    }
}
