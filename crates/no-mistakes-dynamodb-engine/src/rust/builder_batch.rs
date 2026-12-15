use super::builder::{eval_rust_str, unwind_method_chain};
use super::builder_scalar::{eval_rust_opt, OptEval};
use crate::facts::{DynamoTransactionTarget, StaticValue};
use std::collections::BTreeMap;
use syn::spanned::Spanned;
use syn::Expr;

/// Count keys or write items in a `KeysAndAttributes` builder or `Vec` literal.
pub(super) fn count_keys_or_writes(expr: &Expr) -> Option<usize> {
    let (_, chain) = unwind_method_chain(expr);
    let mut keys_count = 0usize;
    let mut has_explicit = false;
    for (m, args, _) in chain {
        match m.to_string().as_str() {
            "keys" => {
                has_explicit = true;
                keys_count += 1;
            }
            "set_keys" => {
                has_explicit = true;
                keys_count += args.first().and_then(|e| count_vec_expr(e))?;
            }
            _ => {}
        }
    }
    if has_explicit {
        Some(keys_count)
    } else {
        count_vec_expr(expr)
    }
}

/// Count items in a `vec![...]` macro, array literal, or `Some(...)` wrapper.
pub(super) fn count_vec_expr(expr: &Expr) -> Option<usize> {
    match expr {
        Expr::Macro(mac) if mac.mac.path.is_ident("vec") => {
            parse_vec_macro_exprs(mac).map(|v| v.len())
        }
        Expr::Array(arr) => Some(arr.elems.len()),
        Expr::Call(call) if is_some_call(call) => call.args.first().and_then(count_vec_expr),
        _ => None,
    }
}

/// Extract transaction targets from a `vec![...]` macro, array literal, or `Some(...)`.
pub(super) fn extract_transact_vec(expr: &Expr) -> Option<Vec<DynamoTransactionTarget>> {
    match expr {
        Expr::Macro(mac) if mac.mac.path.is_ident("vec") => Some(
            parse_vec_macro_exprs(mac)?
                .iter()
                .map(|item| extract_transact_target(item, item.span().start().line))
                .collect(),
        ),
        Expr::Array(arr) => Some(
            arr.elems
                .iter()
                .map(|item| extract_transact_target(item, item.span().start().line))
                .collect(),
        ),
        Expr::Call(call) if is_some_call(call) => call.args.first().and_then(extract_transact_vec),
        _ => None,
    }
}

pub(super) fn extract_transact_target(expr: &Expr, line: usize) -> DynamoTransactionTarget {
    let (_, outer) = unwind_method_chain(expr);
    for (m, args, _) in outer {
        let name = m.to_string();
        if matches!(
            name.as_str(),
            "put" | "update" | "delete" | "condition_check" | "get"
        ) {
            if let Some(inner_expr) = args.first() {
                return extract_inner_transact_target(inner_expr, line);
            }
        }
    }
    extract_inner_transact_target(expr, line)
}

fn extract_inner_transact_target(expr: &Expr, line: usize) -> DynamoTransactionTarget {
    let (_, chain) = unwind_method_chain(expr);
    let mut table = StaticValue::Unknown;
    let mut key_map = BTreeMap::new();
    let mut has_unknown_key = false;
    let mut is_item = false;
    for (m, args, _) in chain {
        let name = m.to_string();
        if name == "table_name" {
            table = args
                .first()
                .and_then(|e| eval_rust_str(e))
                .map_or(StaticValue::Unknown, StaticValue::Known);
        } else if name == "set_table_name" {
            table = match eval_rust_opt(args.first().copied(), eval_rust_str) {
                OptEval::Some(t) => StaticValue::Known(t),
                OptEval::None | OptEval::Dynamic => StaticValue::Unknown,
            };
        } else if name == "key" || name == "item" {
            is_item = name == "item";
            match (
                args.first().and_then(|e| eval_rust_str(e)),
                args.get(1).and_then(|e| eval_attr_s(e)),
            ) {
                (Some(k), Some(v)) => {
                    key_map.insert(k, v);
                }
                (Some(k), None) => {
                    key_map.remove(&k);
                    has_unknown_key = true;
                }
                (None, _) => {
                    key_map.clear();
                    has_unknown_key = true;
                }
            }
        } else if name == "set_key" || name == "set_item" {
            is_item = name == "set_item";
            key_map.clear();
            has_unknown_key = true;
        }
    }
    let key_fingerprint = if has_unknown_key || key_map.is_empty() {
        StaticValue::Unknown
    } else {
        serde_json::to_string(&key_map)
            .map(StaticValue::Known)
            .unwrap_or(StaticValue::Unknown)
    };
    DynamoTransactionTarget {
        table,
        key_fingerprint,
        line,
        attributes: key_map,
        is_item,
    }
}

pub(super) fn eval_attr_s(expr: &Expr) -> Option<String> {
    if let Expr::Call(call) = expr {
        if let Some(arg) = call.args.first() {
            return eval_rust_str(arg);
        }
    }
    eval_rust_str(expr)
}

fn is_some_call(call: &syn::ExprCall) -> bool {
    matches!(&*call.func, Expr::Path(p) if p.path.is_ident("Some"))
}

fn parse_vec_macro_exprs(mac: &syn::ExprMacro) -> Option<Vec<Expr>> {
    mac.mac
        .parse_body_with(syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated)
        .ok()
        .map(|items| items.into_iter().collect())
}
