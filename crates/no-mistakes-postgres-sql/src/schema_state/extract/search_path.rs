use super::ident_parts;
use crate::idents::ident_key;
use crate::schema_state::events::SqlSchemaEventKind;
use sqlparser::ast::{
    ContextModifier, DiscardObject, Expr, FunctionArg, FunctionArgExpr, FunctionArguments,
    GroupByExpr, Reset, SelectItem, Set, SetExpr, Statement, Value,
};
mod identifier_list;
use identifier_list::parse_search_path_list;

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

fn extract_set_config_search_path(query: &sqlparser::ast::Query) -> Option<SqlSchemaEventKind> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let calls: Vec<_> = select
        .projection
        .iter()
        .filter_map(set_config_args)
        .collect();
    let args = calls.first().copied()?;
    let multiple = calls.len() > 1;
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
    if matches!(select.selection.as_ref(), Some(Expr::Value(value)) if value.value == Value::Boolean(false))
        && select.from.is_empty()
    {
        return None;
    }
    let local = if multiple {
        calls
            .iter()
            .all(|call| call.get(2).and_then(bool_arg) == Some(true))
            .then_some(true)
    } else {
        args.get(2).and_then(bool_arg)
    };
    if !unconditional || multiple || args.first().and_then(string_arg).is_none() {
        return Some(SqlSchemaEventKind::UnknownSearchPath { local });
    }
    let (Some(value), Some(local)) = (
        args.get(1)
            .and_then(string_arg)
            .and_then(|value| parse_search_path_list(&value)),
        local,
    ) else {
        return Some(SqlSchemaEventKind::UnknownSearchPath { local });
    };
    Some(SqlSchemaEventKind::SearchPath {
        schemas: value,
        default: false,
        local,
    })
}

fn set_config_args(item: &SelectItem) -> Option<&[FunctionArg]> {
    let (SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. }) = item else {
        return None;
    };
    let mut inner = crate::idents::unwrap_expr(expr);
    while let Expr::Cast { expr, .. } = inner {
        inner = crate::idents::unwrap_expr(expr);
    }
    let Expr::Function(function) = inner else {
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
    if list
        .args
        .first()
        .and_then(string_arg)
        .is_some_and(|setting| !setting.eq_ignore_ascii_case("search_path"))
    {
        return None;
    }
    Some(&list.args)
}

fn string_arg(arg: &FunctionArg) -> Option<String> {
    let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
        return None;
    };
    match crate::idents::unwrap_expr(expr) {
        Expr::Value(value) => match &value.value {
            Value::SingleQuotedString(s)
            | Value::EscapedStringLiteral(s)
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
