use super::builder_scalar::apply_scalar_setter;
use super::builder_setters::{apply_structured_setter, finalize_batch_size};
use super::scope::BuilderAccum;
use crate::facts::{DynamoOpKind, DynamoOperationFact, StaticValue};
use rustc_hash::FxHashMap;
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

fn is_string_from_or_some(call: &ExprCall) -> bool {
    let Expr::Path(path) = &*call.func else {
        return false;
    };
    let text: String = path
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::");
    matches!(text.as_str(), "String::from" | "Some" | "AttributeValue::S")
}

/// Apply builder setter calls (`.table_name(...)`, `.limit(...)`, etc.) to `fact`.
pub(super) fn apply_chain_setters(
    chain: &[ChainStep<'_>],
    fact: &mut DynamoOperationFact,
    accum: &mut BuilderAccum,
    local_vecs: &[FxHashMap<String, Option<usize>>],
) {
    let mut attrs = match &fact.written_attributes {
        StaticValue::Known(existing) => existing.clone(),
        StaticValue::Unknown => BTreeSet::new(),
    };
    let mut dynamic_item = false;

    for step in chain {
        let name = step.0.to_string();
        if !apply_scalar_setter(&name, &step.1, fact) {
            apply_structured_setter(
                &name,
                step,
                fact,
                &mut attrs,
                &mut dynamic_item,
                accum,
                local_vecs,
            );
        }
        if !accum.indexes.is_empty() {
            match name.as_str() {
                "index_name" | "set_index_name" => {
                    accum.indexes = fact
                        .index_name
                        .known()
                        .into_iter()
                        .flat_map(|index| {
                            accum
                                .indexes
                                .iter()
                                .map(move |(_, mode)| (index.clone(), mode.clone()))
                        })
                        .collect();
                }
                "consistent_read" | "set_consistent_read" => {
                    accum.indexes = accum
                        .indexes
                        .iter()
                        .map(|(index, _)| (index.clone(), fact.consistent_read.clone()))
                        .collect();
                }
                _ => {}
            }
        }
    }

    finalize_batch_size(fact, accum);
    if dynamic_item {
        fact.written_attributes = StaticValue::Unknown;
    } else if !attrs.is_empty() {
        fact.written_attributes = StaticValue::Known(attrs);
    }
}

pub(super) fn set_str_opt(
    val: Option<String>,
    dst: &mut StaticValue<String>,
    unresolved: &mut bool,
) {
    match val {
        Some(v) => *dst = StaticValue::Known(v),
        None => {
            *dst = StaticValue::Unknown;
            *unresolved = true;
        }
    }
}

pub(super) fn apply_opt_str(
    expr: Option<&Expr>,
    dst: &mut StaticValue<String>,
    unresolved: &mut bool,
) {
    match super::builder_scalar::eval_rust_opt(expr, eval_rust_str) {
        super::builder_scalar::OptEval::Some(s) => *dst = StaticValue::Known(s),
        super::builder_scalar::OptEval::None => *dst = StaticValue::Unknown,
        super::builder_scalar::OptEval::Dynamic => {
            *dst = StaticValue::Unknown;
            *unresolved = true;
        }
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

pub(super) fn joined_indexes(
    left: &DynamoOperationFact,
    a: &BuilderAccum,
    right: &DynamoOperationFact,
    b: &BuilderAccum,
) -> BTreeSet<(String, StaticValue<bool>)> {
    let mut names = BTreeSet::new();
    for (fact, state) in [(left, a), (right, b)] {
        if !state.indexes.is_empty() {
            names.extend(state.indexes.iter().cloned());
        } else if let Some(name) = fact.index_name.known() {
            names.insert((name.clone(), fact.consistent_read.clone()));
        } else {
            return BTreeSet::new();
        }
    }
    names
}
