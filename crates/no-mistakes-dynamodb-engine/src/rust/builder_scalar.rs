use super::builder::{apply_opt_str, eval_rust_str, set_str_opt};
use crate::facts::{DynamoOperationFact, StaticValue};
use syn::{Expr, Lit, Path};

pub(super) enum OptEval<T> {
    Some(T),
    None,
    Dynamic,
}

fn path_text(path: &Path) -> String {
    path.segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

pub(super) fn unwrap_paren(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(p) = expr {
        expr = &p.expr;
    }
    expr
}

pub(super) fn is_some_call(call: &syn::ExprCall) -> bool {
    let Expr::Path(path) = &*call.func else {
        return false;
    };
    matches!(
        path_text(&path.path).as_str(),
        "Some" | "Option::Some" | "std::option::Option::Some"
    )
}

pub(super) fn eval_rust_bool(expr: &Expr) -> Option<bool> {
    match unwrap_paren(expr) {
        Expr::Lit(lit) => matches!(lit.lit, Lit::Bool(ref b) if b.value)
            .then_some(true)
            .or_else(|| matches!(lit.lit, Lit::Bool(ref b) if !b.value).then_some(false)),
        Expr::Call(call) if is_some_call(call) => call.args.first().and_then(eval_rust_bool),
        _ => None,
    }
}

pub(super) fn eval_rust_u64(expr: &Expr) -> Option<u64> {
    match unwrap_paren(expr) {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Int(i) => i.base10_parse::<u64>().ok(),
            _ => None,
        },
        Expr::Call(call) if is_some_call(call) => call.args.first().and_then(eval_rust_u64),
        _ => None,
    }
}

pub(super) fn eval_rust_opt<T>(expr: Option<&Expr>, inner: fn(&Expr) -> Option<T>) -> OptEval<T> {
    let Some(cur) = expr.map(unwrap_paren) else {
        return OptEval::Dynamic;
    };
    if let Expr::Path(p) = cur {
        if matches!(
            path_text(&p.path).as_str(),
            "None" | "Option::None" | "std::option::Option::None"
        ) {
            return OptEval::None;
        }
    }
    if let Expr::Call(call) = cur {
        if is_some_call(call) {
            return call
                .args
                .first()
                .and_then(inner)
                .map_or(OptEval::Dynamic, OptEval::Some);
        }
    }
    inner(cur).map_or(OptEval::Dynamic, OptEval::Some)
}

pub(super) fn apply_scalar_setter(
    name: &str,
    args: &[&Expr],
    fact: &mut DynamoOperationFact,
) -> bool {
    let first = args.first().copied();
    match name {
        "table_name" => {
            fact.possible_tables.clear();
            set_str_opt(
                first.and_then(eval_rust_str),
                &mut fact.table,
                &mut fact.unresolved_builder,
            );
        }
        "set_table_name" => {
            fact.possible_tables.clear();
            apply_opt_str(first, &mut fact.table, &mut fact.unresolved_builder);
        }
        "index_name" => {
            fact.index_name_specified = true;
            fact.index_name_uncertain = false;
            set_str_opt(
                first.and_then(eval_rust_str),
                &mut fact.index_name,
                &mut fact.unresolved_builder,
            );
        }
        "set_index_name" => match eval_rust_opt(first, eval_rust_str) {
            OptEval::None => {
                fact.index_name_specified = false;
                fact.index_name_uncertain = false;
                fact.index_name = StaticValue::Unknown;
            }
            OptEval::Some(s) => {
                fact.index_name_specified = true;
                fact.index_name_uncertain = false;
                fact.index_name = StaticValue::Known(s);
            }
            OptEval::Dynamic => {
                fact.index_name_specified = true;
                fact.index_name_uncertain = true;
                fact.index_name = StaticValue::Unknown;
                fact.unresolved_builder = true;
            }
        },
        "consistent_read" => {
            fact.consistent_read = first
                .and_then(eval_rust_bool)
                .map_or(StaticValue::Unknown, StaticValue::Known);
            fact.consistent_read_uncertain = fact.consistent_read.known().is_none();
        }
        "set_consistent_read" => {
            let value = eval_rust_opt(first, eval_rust_bool);
            fact.consistent_read_uncertain = matches!(value, OptEval::Dynamic);
            fact.consistent_read = match value {
                OptEval::Some(b) => StaticValue::Known(b),
                OptEval::None | OptEval::Dynamic => StaticValue::Unknown,
            };
        }
        "key_condition_expression" => set_str_opt(
            first.and_then(eval_rust_str),
            &mut fact.key_condition_expression,
            &mut fact.unresolved_builder,
        ),
        "set_key_condition_expression" => apply_opt_str(
            first,
            &mut fact.key_condition_expression,
            &mut fact.unresolved_builder,
        ),
        "filter_expression" => {
            fact.filter_expression = first
                .and_then(eval_rust_str)
                .map_or(StaticValue::Unknown, StaticValue::Known);
        }
        "set_filter_expression" => {
            fact.filter_expression = match eval_rust_opt(first, eval_rust_str) {
                OptEval::Some(fe) => StaticValue::Known(fe),
                OptEval::None | OptEval::Dynamic => StaticValue::Unknown,
            };
        }
        "expression_attribute_names" => {
            let second_arg = args.get(1).and_then(|e| eval_rust_str(e));
            match (first.and_then(eval_rust_str), second_arg) {
                (Some(k), Some(v)) => {
                    fact.expression_attribute_names.insert(k, v);
                }
                (Some(k), None) => {
                    fact.expression_attribute_names.remove(&k);
                    fact.expression_attribute_names_uncertain = true;
                }
                (None, _) => {
                    fact.expression_attribute_names.clear();
                    fact.expression_attribute_names_uncertain = true;
                }
            }
        }
        "set_expression_attribute_names" => {
            fact.expression_attribute_names.clear();
            fact.expression_attribute_names_uncertain =
                !matches!(eval_rust_opt(first, eval_rust_str), OptEval::None);
        }
        "limit" => {
            fact.limit = first
                .and_then(eval_rust_u64)
                .map_or(StaticValue::Unknown, StaticValue::Known);
        }
        "set_limit" => {
            fact.limit = match eval_rust_opt(first, eval_rust_u64) {
                OptEval::Some(n) => StaticValue::Known(n),
                OptEval::None | OptEval::Dynamic => StaticValue::Unknown,
            };
        }
        _ => return false,
    }
    true
}
