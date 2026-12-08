mod reachable;
use super::ident_parts;
use super::parse_search_path_list;
use crate::idents::visit_child_exprs;
use crate::schema_state::events::SqlSchemaEventKind;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, GroupByExpr, Query,
    SelectItem, SetExpr, Value,
};

pub(super) fn extract_set_config_search_path(query: &Query) -> Option<SqlSchemaEventKind> {
    let mut total_calls = 0usize;
    let mut all_local_true = true;
    let mut any_nested = false;
    let mut first_local = None;
    reachable::visit_reachable_expressions(query, |expr| {
        if let Expr::Function(function) = expr {
            if let Some(args) = search_path_set_config_args(function) {
                total_calls += 1;
                any_nested |= args.iter().any(arg_has_call_or_subquery);
                let arg_local = args.get(2).and_then(bool_arg);
                if total_calls == 1 {
                    first_local = arg_local;
                }
                all_local_true &= arg_local == Some(true);
            }
        }
    });
    if total_calls == 0 {
        return None;
    }
    let local = if any_nested {
        None
    } else if total_calls > 1 {
        all_local_true.then_some(true)
    } else {
        first_local
    };
    let SetExpr::Select(select) = query.body.as_ref() else {
        return Some(SqlSchemaEventKind::UnknownSearchPath { local });
    };
    let root_calls: Vec<_> = select
        .projection
        .iter()
        .filter_map(set_config_args)
        .collect();
    let empty_group_by = matches!(
        &select.group_by,
        GroupByExpr::Expressions(exprs, mods) if exprs.is_empty() && mods.is_empty()
    );
    let unconditional = query.with.is_none()
        && query.limit_clause.is_none()
        && query.fetch.is_none()
        && select.into.is_none()
        && select.from.is_empty()
        && select.selection.is_none()
        && select.having.is_none()
        && select.qualify.is_none()
        && select.distinct.is_none()
        && empty_group_by;
    if query.with.is_none()
        && query.order_by.is_none()
        && query.limit_clause.is_none()
        && query.fetch.is_none()
        && select.from.is_empty()
        && select.having.is_none()
        && select.qualify.is_none()
        && empty_group_by
        && matches!(select.selection.as_ref(), Some(Expr::Value(value)) if value.value == Value::Boolean(false))
        && !reachable::projection_may_aggregate(select)
    {
        return None;
    }
    let [args] = root_calls.as_slice() else {
        return Some(SqlSchemaEventKind::UnknownSearchPath { local });
    };
    if !unconditional || total_calls != 1 || args.first().and_then(string_arg).is_none() {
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
    search_path_set_config_args(function)
}

fn search_path_set_config_args(function: &Function) -> Option<&[FunctionArg]> {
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
