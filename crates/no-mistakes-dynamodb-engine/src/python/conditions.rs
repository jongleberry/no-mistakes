use super::bindings::{self, Binding, Scope};
use super::syntax::str_literal;
use crate::facts::StaticValue;
use ruff_python_ast::{Expr, ExprCall, Operator};

pub(super) fn is_filter_present(expr: &Expr, scope: &Scope) -> bool {
    match expr {
        Expr::NoneLiteral(_) => false,
        Expr::FString(_) => true,
        _ => bindings::resolve_expr(expr, scope) == Some(Binding::Condition),
    }
}

pub(super) fn key_condition_expr(expr: &Expr, scope: &Scope) -> StaticValue<String> {
    if let Some(text) = str_literal(expr) {
        return StaticValue::Known(text);
    }
    format_boto3_condition(expr, scope).map_or(StaticValue::Unknown, StaticValue::Known)
}

fn format_boto3_condition(expr: &Expr, scope: &Scope) -> Option<String> {
    match expr {
        Expr::BinOp(bin) if bin.op == Operator::BitAnd => {
            let left = format_boto3_condition(&bin.left, scope)?;
            let right = format_boto3_condition(&bin.right, scope)?;
            Some(format!("{left} AND {right}"))
        }
        Expr::Call(call) => format_key_call(call, scope),
        _ => None,
    }
}

fn format_key_call(call: &ExprCall, scope: &Scope) -> Option<String> {
    let Expr::Attribute(attr) = call.func.as_ref() else {
        return None;
    };
    let Expr::Call(key_call) = attr.value.as_ref() else {
        return None;
    };
    if bindings::resolve_expr(&key_call.func, scope) != Some(Binding::KeyCls) {
        return None;
    }
    let key = key_call.arguments.args.first().and_then(str_literal)?;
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
    Some(template.replace("{k}", &key))
}
