use super::ident_parts;
use crate::idents::ident_key;
use crate::schema_state::events::SqlSchemaEventKind;
use sqlparser::ast::{
    ContextModifier, DataType, DiscardObject, Expr, FunctionArg, FunctionArgExpr, Reset, Set,
    Statement, Value,
};
mod identifier_list;
mod set_config;
use identifier_list::parse_search_path_list;
pub(crate) use set_config::{
    count_search_path_set_configs, extract_set_config_search_path, is_provably_unevaluated_select,
};

pub(super) fn extract(statement: &Statement) -> Option<SqlSchemaEventKind> {
    match statement {
        Statement::Set(Set::SingleAssignment {
            variable,
            scope,
            values,
            ..
        }) if is_search_path(variable) => {
            if matches!(values.as_slice(), [Expr::Identifier(ident)]
                if ident.quote_style.is_none() && ident.value.eq_ignore_ascii_case("default"))
            {
                return Some(SqlSchemaEventKind::SearchPath {
                    schemas: Vec::new(),
                    default: true,
                    local: *scope == Some(ContextModifier::Local),
                });
            }
            let Some(schemas) = values.iter().map(extract_schema_expr).collect() else {
                return Some(SqlSchemaEventKind::UnknownSearchPath {
                    local: Some(*scope == Some(ContextModifier::Local)),
                });
            };
            Some(SqlSchemaEventKind::SearchPath {
                schemas,
                default: false,
                local: *scope == Some(ContextModifier::Local),
            })
        }
        Statement::Reset(reset)
            if matches!(&reset.reset, Reset::ALL)
                || matches!(&reset.reset, Reset::ConfigurationParameter(name) if is_search_path(name)) =>
        {
            Some(SqlSchemaEventKind::SearchPath {
                schemas: Vec::new(),
                default: true,
                local: false,
            })
        }
        Statement::Discard {
            object_type: DiscardObject::ALL,
        } => Some(SqlSchemaEventKind::DiscardSession),
        Statement::Discard {
            object_type: DiscardObject::TEMP,
        } => Some(SqlSchemaEventKind::DiscardTemp { conditional: false }),
        Statement::Query(query) => extract_set_config_search_path(query),
        _ => None,
    }
}

fn is_search_path(name: &sqlparser::ast::ObjectName) -> bool {
    let parts = ident_parts(name);
    matches!(parts.as_slice(), [name] if name.eq_ignore_ascii_case("search_path"))
}

fn extract_schema_expr(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Identifier(ident) => Some(ident_key(ident)),
        Expr::Value(value) => match &value.value {
            Value::SingleQuotedString(text)
            | Value::DoubleQuotedString(text)
            | Value::EscapedStringLiteral(text) => Some(text.clone()),
            Value::DollarQuotedString(text) => Some(text.value.clone()),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn bool_arg(arg: &FunctionArg) -> Option<bool> {
    let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
        return None;
    };
    bool_literal(expr)
}

fn bool_literal(expr: &Expr) -> Option<bool> {
    match crate::idents::unwrap_expr(expr) {
        Expr::Value(value) => match value.value {
            Value::Boolean(b) => Some(b),
            _ => None,
        },
        Expr::Cast {
            expr, data_type, ..
        } if is_boolean_type(data_type) => bool_literal(expr),
        _ => None,
    }
}

fn is_boolean_type(data_type: &DataType) -> bool {
    match data_type {
        DataType::Boolean | DataType::Bool => true,
        DataType::Custom(name, modifiers) if modifiers.is_empty() => {
            let parts = ident_parts(name);
            matches!(
                parts.as_slice(),
                [name] if name.eq_ignore_ascii_case("bool") || name.eq_ignore_ascii_case("boolean")
            ) || matches!(
                parts.as_slice(),
                [schema, name] if schema.eq_ignore_ascii_case("pg_catalog")
                    && (name.eq_ignore_ascii_case("bool") || name.eq_ignore_ascii_case("boolean"))
            )
        }
        _ => false,
    }
}
