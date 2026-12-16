use super::{bool_arg, ident_parts, parse_search_path_list};
use crate::erased_visit_fn::visit_expressions;
use crate::idents::visit_child_exprs;
use crate::schema_state::events::SqlSchemaEventKind;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, GroupByExpr, Query,
    SelectItem, SetExpr, Value,
};
use std::ops::ControlFlow;

fn empty_group_by(group_by: &GroupByExpr) -> bool {
    matches!(group_by, GroupByExpr::Expressions(e, m) if e.is_empty() && m.is_empty())
}

pub(crate) fn is_provably_unevaluated_select(select: &sqlparser::ast::Select) -> bool {
    if !select.from.is_empty() || select.having.is_some() || !empty_group_by(&select.group_by) {
        return false;
    }
    if !matches!(
        select.selection.as_ref(),
        Some(Expr::Value(v)) if v.value == Value::Boolean(false)
    ) {
        return false;
    }
    visit_expressions(&select.projection, |expr| match expr {
        Expr::Subquery(_) | Expr::Exists { .. } => ControlFlow::Break(()),
        Expr::Function(f)
            if set_config_function_args(f).is_none()
                || f.filter.is_some()
                || !f.within_group.is_empty()
                || f.over.is_some() =>
        {
            ControlFlow::Break(())
        }
        _ => ControlFlow::Continue(()),
    })
    .is_continue()
}

pub(crate) fn extract_set_config_search_path(query: &Query) -> Option<SqlSchemaEventKind> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    if is_provably_unevaluated_select(select) {
        return query.with.as_ref().and_then(|with| {
            let (total, any_non_local) = count_search_path_set_configs(with);
            (total > 0).then_some(SqlSchemaEventKind::UnknownSearchPath {
                local: (!any_non_local).then_some(true),
            })
        });
    }
    let calls: Vec<_> = select
        .projection
        .iter()
        .filter_map(set_config_args)
        .collect();
    let args = calls.first().copied()?;
    let multiple = calls.len() > 1;
    let unconditional = query.with.is_none()
        && query.limit_clause.is_none()
        && query.fetch.is_none()
        && select.from.is_empty()
        && select.selection.is_none()
        && select.having.is_none()
        && select.qualify.is_none()
        && select.distinct.is_none()
        && empty_group_by(&select.group_by);
    let has_nested = calls
        .iter()
        .any(|call| call.iter().any(arg_has_call_or_subquery));
    let (total_calls, any_non_local) = count_search_path_set_configs(query);
    if total_calls > calls.len() {
        return Some(SqlSchemaEventKind::UnknownSearchPath {
            local: (!any_non_local && !has_nested).then_some(true),
        });
    }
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

pub(crate) fn count_search_path_set_configs(node: &impl sqlparser::ast::Visit) -> (usize, bool) {
    let mut total = 0usize;
    let mut any_non_local = false;
    let _: ControlFlow<()> = visit_expressions(node, |expr| {
        if let Expr::Function(function) = expr {
            if let Some(args) = set_config_function_args(function) {
                total += 1;
                any_non_local |= args.get(2).and_then(bool_arg) != Some(true);
            }
        }
        ControlFlow::Continue(())
    });
    (total, any_non_local)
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
    set_config_function_args(function)
}

fn set_config_function_args(function: &Function) -> Option<&[FunctionArg]> {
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
