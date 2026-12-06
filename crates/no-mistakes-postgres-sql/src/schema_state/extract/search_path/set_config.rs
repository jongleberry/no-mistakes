use super::ident_parts;
use super::parse_search_path_list;
use crate::idents::visit_child_exprs;
use crate::schema_state::events::SqlSchemaEventKind;
use sqlparser::ast::{
    Expr, FunctionArg, FunctionArgExpr, FunctionArguments, GroupByExpr, Query, SelectItem, SetExpr,
    Value,
};

pub(super) fn extract_set_config_search_path(query: &Query) -> Option<SqlSchemaEventKind> {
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
    let has_nested = calls
        .iter()
        .any(|call| call.iter().any(arg_has_call_or_subquery));
    let local = if has_nested {
        None
    } else if multiple {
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

fn arg_has_call_or_subquery(arg: &FunctionArg) -> bool {
    fn expr_has_call(expr: &Expr) -> bool {
        let expr = crate::idents::unwrap_expr(expr);
        if matches!(
            expr,
            Expr::Function(_) | Expr::Subquery(_) | Expr::Exists { .. }
        ) {
            return true;
        }
        let mut found = false;
        visit_child_exprs(expr, &mut |child| {
            found = found || expr_has_call(child);
        });
        found
    }
    matches!(
        arg,
        FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))
            | FunctionArg::Named {
                arg: FunctionArgExpr::Expr(expr),
                ..
            } if expr_has_call(expr)
    )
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
