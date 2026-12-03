use super::ident_parts;
use crate::idents::ident_key;
use crate::schema_state::events::SqlSchemaEventKind;
use crate::schema_state::model::SchemaCoverageCategory;
use sqlparser::ast::{
    ContextModifier, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, GroupByExpr, Reset,
    SelectItem, Set, SetExpr, Statement, Value,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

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
            let schemas = values.iter().flat_map(extract_schema_expr).collect();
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
        Statement::Query(query) => extract_set_config_search_path(query),
        _ => None,
    }
}

fn is_search_path(name: &sqlparser::ast::ObjectName) -> bool {
    let parts = ident_parts(name);
    matches!(parts.as_slice(), [name] if name.eq_ignore_ascii_case("search_path"))
}

fn extract_schema_expr(expr: &Expr) -> Vec<String> {
    match expr {
        Expr::Identifier(ident) => vec![ident_key(ident)],
        Expr::Value(value) => match &value.value {
            Value::SingleQuotedString(text) | Value::DoubleQuotedString(text) => {
                vec![text.clone()]
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn extract_set_config_search_path(query: &sqlparser::ast::Query) -> Option<SqlSchemaEventKind> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. }] =
        select.projection.as_slice()
    else {
        return None;
    };
    let Expr::Function(function) = crate::idents::unwrap_expr(expr) else {
        return None;
    };
    let fn_parts = ident_parts(&function.name);
    let is_set_config = match fn_parts.as_slice() {
        [name] => name == "set_config",
        [schema, name] => schema == "pg_catalog" && name == "set_config",
        _ => false,
    };
    if !is_set_config {
        return None;
    }
    let FunctionArguments::List(list) = &function.args else {
        return None;
    };
    let setting = string_arg(list.args.first()?)?;
    if !setting.eq_ignore_ascii_case("search_path") {
        return None;
    }
    let empty_group_by = matches!(
        &select.group_by,
        GroupByExpr::Expressions(exprs, mods) if exprs.is_empty() && mods.is_empty()
    );
    let unconditional = query.with.is_none()
        && query.limit_clause.is_none()
        && query.fetch.is_none()
        && select.from.is_empty()
        && select.selection.is_none()
        && select.having.is_none()
        && select.qualify.is_none()
        && select.distinct.is_none()
        && empty_group_by;
    if !unconditional {
        return Some(SqlSchemaEventKind::Opaque {
            target: None,
            categories: SchemaCoverageCategory::ALL.to_vec(),
            reason: "conditional set_config('search_path', ...) cannot be evaluated statically"
                .to_string(),
        });
    }
    let value = string_arg(list.args.get(1)?)?;
    let local = match list.args.get(2) {
        None => false,
        Some(arg) => match bool_arg(arg) {
            Some(flag) => flag,
            None => {
                return Some(SqlSchemaEventKind::Opaque {
                    target: None,
                    categories: SchemaCoverageCategory::ALL.to_vec(),
                    reason: "non-literal set_config('search_path', ...) scope cannot be evaluated statically"
                        .to_string(),
                });
            }
        },
    };
    Some(SqlSchemaEventKind::SearchPath {
        schemas: parse_search_path_list(&value),
        default: false,
        local,
    })
}

fn string_arg(arg: &FunctionArg) -> Option<String> {
    let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
        return None;
    };
    match crate::idents::unwrap_expr(expr) {
        Expr::Value(value) => match &value.value {
            Value::SingleQuotedString(s)
            | Value::DollarQuotedString(sqlparser::ast::DollarQuotedString { value: s, .. }) => {
                Some(s.clone())
            }
            _ => None,
        },
        _ => None,
    }
}

fn bool_arg(arg: &FunctionArg) -> Option<bool> {
    let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
        return None;
    };
    match crate::idents::unwrap_expr(expr) {
        Expr::Value(value) => match value.value {
            Value::Boolean(b) => Some(b),
            _ => None,
        },
        _ => None,
    }
}

fn parse_search_path_list(value: &str) -> Vec<String> {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, value).tokenize() else {
        return Vec::new();
    };
    tokens
        .into_iter()
        .filter_map(|token| match token {
            Token::Word(word) => Some(if word.quote_style.is_some() {
                word.value
            } else {
                word.value.to_ascii_lowercase()
            }),
            _ => None,
        })
        .collect()
}
