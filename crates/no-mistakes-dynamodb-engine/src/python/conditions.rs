use super::bindings::{self, Binding, Scope};
use super::syntax::{has_kwargs_unpack, int_literal, kwarg, pos_or_kwarg, str_literal};
use crate::facts::StaticValue;
use ruff_python_ast::{Expr, ExprCall, Operator};
use std::collections::BTreeMap;

pub(super) fn is_filter_present(expr: &Expr, scope: &Scope) -> bool {
    match expr {
        Expr::NoneLiteral(_) => false,
        Expr::FString(_) => true,
        _ => match bindings::resolve_expr(expr, scope) {
            Some(Binding::Condition) => true,
            Some(Binding::Uncertain(u)) => u.condition,
            _ => false,
        },
    }
}

pub(super) fn is_max_items_capped(call: &ExprCall) -> bool {
    if has_kwargs_unpack(call) {
        return false;
    }
    if ["FilterExpression", "ScanFilter", "QueryFilter"]
        .into_iter()
        .any(|name| kwarg(call, name).is_some_and(|e| !matches!(e, Expr::NoneLiteral(_))))
    {
        return false;
    }
    if let Some(select) = kwarg(call, "Select") {
        if !matches!(select, Expr::NoneLiteral(_))
            && !matches!(
                str_literal(select).as_deref(),
                Some("ALL_ATTRIBUTES" | "ALL_PROJECTED_ATTRIBUTES" | "SPECIFIC_ATTRIBUTES")
            )
        {
            return false;
        }
    }
    let Some(Expr::Dict(dict)) = kwarg(call, "PaginationConfig") else {
        return false;
    };
    let mut max_items = None;
    for item in &dict.items {
        let Some(key_expr) = &item.key else {
            max_items = None;
            continue;
        };
        match str_literal(key_expr).as_deref() {
            Some("MaxItems") => max_items = int_literal(&item.value),
            Some(_) => {}
            None => max_items = None,
        }
    }
    max_items.is_some_and(|n| n > 0)
}

pub(super) fn key_condition_expr(
    expr: &Expr,
    scope: &Scope,
    names: &mut BTreeMap<String, String>,
) -> StaticValue<String> {
    if let Some(text) = str_literal(expr) {
        return StaticValue::Known(text);
    }
    let mut pending = BTreeMap::new();
    let Some(formatted) = format_boto3_condition(expr, scope, names, &mut pending) else {
        return StaticValue::Unknown;
    };
    names.extend(pending);
    StaticValue::Known(formatted)
}

fn format_boto3_condition(
    expr: &Expr,
    scope: &Scope,
    existing: &BTreeMap<String, String>,
    pending: &mut BTreeMap<String, String>,
) -> Option<String> {
    match expr {
        Expr::BinOp(bin) if bin.op == Operator::BitAnd => {
            let left = format_boto3_condition(&bin.left, scope, existing, pending)?;
            let right = format_boto3_condition(&bin.right, scope, existing, pending)?;
            Some(format!("{left} AND {right}"))
        }
        Expr::Call(call) => format_key_call(call, scope, existing, pending),
        _ => None,
    }
}

fn format_key_call(
    call: &ExprCall,
    scope: &Scope,
    existing: &BTreeMap<String, String>,
    pending: &mut BTreeMap<String, String>,
) -> Option<String> {
    let Expr::Attribute(attr) = call.func.as_ref() else {
        return None;
    };
    let Expr::Call(key_call) = attr.value.as_ref() else {
        return None;
    };
    if bindings::resolve_expr(&key_call.func, scope) != Some(Binding::KeyCls) {
        return None;
    }
    let key = pos_or_kwarg(key_call, 0, "name").and_then(str_literal)?;
    let template = [
        ("eq", "{k} = :v"),
        ("lt", "{k} < :v"),
        ("lte", "{k} <= :v"),
        ("gt", "{k} > :v"),
        ("gte", "{k} >= :v"),
        ("begins_with", "begins_with({k}, :v)"),
        ("between", "{k} BETWEEN :v AND :v"),
    ]
    .into_iter()
    .find(|&(name, _)| name == attr.attr.as_str())?
    .1;
    let alias = fresh_alias(existing, pending, key);
    Some(template.replace("{k}", &alias))
}

fn fresh_alias(
    existing: &BTreeMap<String, String>,
    pending: &mut BTreeMap<String, String>,
    key: String,
) -> String {
    let mut index = 0usize;
    loop {
        let candidate = format!("#__nm_k{index}");
        if !existing.contains_key(&candidate) && !pending.contains_key(&candidate) {
            pending.insert(candidate.clone(), key);
            return candidate;
        }
        index += 1;
    }
}
