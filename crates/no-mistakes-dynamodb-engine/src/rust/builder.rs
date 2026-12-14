use super::builder_setters::apply_structured_setter;
use crate::facts::{DynamoOpKind, DynamoOperationFact, StaticValue};
use std::collections::BTreeSet;
use syn::{Expr, ExprCall, Lit};

/// One method call step `(method_name, args, line)` in a builder chain.
pub(super) type ChainStep<'a> = (&'a syn::Ident, Vec<&'a Expr>, usize);

/// Unwind a chained method call expression into `(root_expr, Vec<ChainStep>)`.
pub(super) fn unwind_method_chain(expr: &Expr) -> (&Expr, Vec<ChainStep<'_>>) {
    let mut chain = Vec::new();
    let mut cur = expr;
    while let Expr::MethodCall(call) = cur {
        let args = call.args.iter().collect();
        let line = call.method.span().start().line;
        chain.push((&call.method, args, line));
        cur = &call.receiver;
    }
    chain.reverse();
    (cur, chain)
}

pub(super) fn eval_rust_str(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Str(s) => Some(s.value()),
            _ => None,
        },
        Expr::MethodCall(mc)
            if matches!(
                mc.method.to_string().as_str(),
                "to_string" | "into" | "to_owned"
            ) =>
        {
            eval_rust_str(&mc.receiver)
        }
        Expr::Call(call) if is_string_from_or_some(call) => {
            call.args.first().and_then(eval_rust_str)
        }
        Expr::Paren(p) => eval_rust_str(&p.expr),
        _ => None,
    }
}

fn eval_rust_bool(expr: &Expr) -> Option<bool> {
    match expr {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Bool(b) => Some(b.value),
            _ => None,
        },
        Expr::Paren(p) => eval_rust_bool(&p.expr),
        _ => None,
    }
}

fn eval_rust_u64(expr: &Expr) -> Option<u64> {
    match expr {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Int(i) => i.base10_parse::<u64>().ok(),
            _ => None,
        },
        Expr::Paren(p) => eval_rust_u64(&p.expr),
        _ => None,
    }
}

fn is_string_from_or_some(call: &ExprCall) -> bool {
    let Expr::Path(path) = &*call.func else {
        return false;
    };
    let text = path
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::");
    matches!(text.as_str(), "String::from" | "Some" | "AttributeValue::S")
}

/// Apply builder setter calls (`.table_name(...)`, `.limit(...)`, etc.) to `fact`.
pub(super) fn apply_chain_setters(chain: &[ChainStep<'_>], fact: &mut DynamoOperationFact) {
    let mut attrs = match &fact.written_attributes {
        StaticValue::Known(existing) => existing.clone(),
        StaticValue::Unknown => BTreeSet::new(),
    };
    let mut dynamic_item = false;
    let mut request_items_count = 0usize;
    let mut transact_count = 0usize;

    for step in chain {
        let name = step.0.to_string();
        if !apply_scalar_setter(&name, &step.1, fact) {
            apply_structured_setter(
                &name,
                step,
                fact,
                &mut attrs,
                &mut dynamic_item,
                &mut request_items_count,
                &mut transact_count,
            );
        }
    }

    if request_items_count > 0 {
        fact.batch_size = match fact.batch_size {
            StaticValue::Known(existing) => StaticValue::Known(existing + request_items_count),
            StaticValue::Unknown => StaticValue::Known(request_items_count),
        };
    }
    if transact_count > 0 {
        fact.batch_size = match fact.batch_size {
            StaticValue::Known(existing) => StaticValue::Known(existing + transact_count),
            StaticValue::Unknown => StaticValue::Known(transact_count),
        };
    }
    if dynamic_item {
        fact.written_attributes = StaticValue::Unknown;
    } else if !attrs.is_empty() {
        fact.written_attributes = StaticValue::Known(attrs);
    }
}

fn apply_scalar_setter(name: &str, args: &[&Expr], fact: &mut DynamoOperationFact) -> bool {
    match name {
        "table_name" => set_str_opt(
            args.first().and_then(|e| eval_rust_str(e)),
            &mut fact.table,
            &mut fact.unresolved_builder,
        ),
        "index_name" => set_str_opt(
            args.first().and_then(|e| eval_rust_str(e)),
            &mut fact.index_name,
            &mut fact.unresolved_builder,
        ),
        "consistent_read" => {
            if let Some(b) = args.first().and_then(|e| eval_rust_bool(e)) {
                fact.consistent_read = StaticValue::Known(b);
            }
        }
        "key_condition_expression" => set_str_opt(
            args.first().and_then(|e| eval_rust_str(e)),
            &mut fact.key_condition_expression,
            &mut fact.unresolved_builder,
        ),
        "filter_expression" => {
            if let Some(fe) = args.first().and_then(|e| eval_rust_str(e)) {
                fact.filter_expression = StaticValue::Known(fe);
            }
        }
        "expression_attribute_names" => {
            if let (Some(k), Some(v)) = (
                args.first().and_then(|e| eval_rust_str(e)),
                args.get(1).and_then(|e| eval_rust_str(e)),
            ) {
                fact.expression_attribute_names.insert(k, v);
            }
        }
        "limit" => {
            if let Some(n) = args.first().and_then(|e| eval_rust_u64(e)) {
                fact.limit = StaticValue::Known(n);
            }
        }
        _ => return false,
    }
    true
}

fn set_str_opt(val: Option<String>, dst: &mut StaticValue<String>, unresolved: &mut bool) {
    match val {
        Some(v) => *dst = StaticValue::Known(v),
        None => *unresolved = true,
    }
}

pub(super) fn map_method_op(method: &str) -> Option<DynamoOpKind> {
    match method {
        "scan" => Some(DynamoOpKind::Scan),
        "query" => Some(DynamoOpKind::Query),
        "get_item" => Some(DynamoOpKind::GetItem),
        "put_item" => Some(DynamoOpKind::PutItem),
        "update_item" => Some(DynamoOpKind::UpdateItem),
        "delete_item" => Some(DynamoOpKind::DeleteItem),
        "batch_get_item" => Some(DynamoOpKind::BatchGetItem),
        "batch_write_item" => Some(DynamoOpKind::BatchWriteItem),
        "transact_write_items" => Some(DynamoOpKind::TransactWriteItems),
        "transact_get_items" => Some(DynamoOpKind::TransactGetItems),
        _ => None,
    }
}
