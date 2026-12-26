use super::builder::{eval_rust_str, ChainStep};
use super::builder_batch::{
    count_keys_or_writes, count_vec_expr, eval_attr_s, extract_transact_target,
    extract_transact_vec,
};
use super::scope::BuilderAccum;
use crate::facts::{DynamoOpKind, DynamoOperationFact, StaticValue};
use rustc_hash::FxHashMap;
use std::collections::BTreeSet;
use syn::Expr;

pub(super) fn apply_structured_setter(
    name: &str,
    chain_step: &ChainStep<'_>,
    fact: &mut DynamoOperationFact,
    attrs: &mut BTreeSet<String>,
    accum: &mut BuilderAccum,
    local_vecs: &[FxHashMap<String, Option<usize>>],
) {
    let (_, args, line) = chain_step;
    match name {
        "item" | "key" => {
            if let Some(k) = args.first().and_then(|e| eval_rust_str(e)) {
                let lit = args.get(1).and_then(|e| eval_attr_s(e));
                if fact.partition_key_literal.is_none()
                    && matches!(k.as_str(), "pk" | "PK" | "partitionKey")
                {
                    fact.partition_key_literal = lit.clone();
                }
                // This call replaces what the paths before it wrote.
                fact.path_string_attributes.remove(&k);
                match lit {
                    Some(val) => fact.written_string_attributes.insert(k.clone(), val),
                    None => fact.written_string_attributes.remove(&k),
                };
                attrs.insert(k);
            } else {
                accum.dynamic_item = true;
            }
        }
        "set_item" | "set_key" => accum.dynamic_item = true,
        "request_items" => {
            let table = args.first().and_then(|e| eval_rust_str(e));
            let count = args.get(1).and_then(|e| count_keys_or_writes(e));
            if let Some(t) = table {
                if fact.table == StaticValue::Unknown {
                    fact.table = StaticValue::Known(t.clone());
                }
                if count.is_none() {
                    fact.unresolved_builder = true;
                }
                accum.request_item_tables.insert(t, count);
            } else {
                accum.request_item_tables.clear();
                accum.dynamic_request_items = true;
                fact.unresolved_builder = true;
            }
        }
        "set_request_items" => {
            accum.request_item_tables.clear();
            accum.dynamic_request_items = true;
            fact.batch_size = StaticValue::Unknown;
            fact.batch_min_size = None;
            fact.unresolved_builder = true;
        }
        "transact_items" => {
            if let Some(arg0) = args.first() {
                let target = extract_transact_target(arg0, *line);
                for branch in &mut fact.transaction_target_branches {
                    branch.push(target.clone());
                }
                fact.transaction_targets.push(target);
            }
            if !accum.dynamic_transact_items {
                fact.batch_size = match fact.batch_size {
                    StaticValue::Known(n) => StaticValue::Known(n + 1),
                    StaticValue::Unknown => StaticValue::Known(1),
                };
            }
        }
        "set_transact_items" => {
            fact.transaction_targets.clear();
            fact.transaction_target_branches.clear();
            fact.transaction_branches_truncated = false;
            if let Some(targets) = args.first().and_then(|e| extract_transact_vec(e)) {
                accum.dynamic_transact_items = false;
                fact.batch_size = StaticValue::Known(targets.len());
                fact.transaction_targets = targets;
            } else if let Some(len) = args.first().and_then(|e| {
                count_vec_expr(e).or_else(|| {
                    if let Expr::Path(p) = e {
                        p.path
                            .get_ident()
                            .and_then(|id| lookup_scoped_vec(local_vecs, &id.to_string()))
                    } else {
                        None
                    }
                })
            }) {
                accum.dynamic_transact_items = false;
                fact.batch_size = StaticValue::Known(len);
            } else {
                accum.dynamic_transact_items = true;
                fact.batch_size = StaticValue::Unknown;
                fact.unresolved_builder = true;
            }
        }
        _ => {}
    }
}

fn lookup_scoped_vec(scopes: &[FxHashMap<String, Option<usize>>], name: &str) -> Option<usize> {
    for scope in scopes.iter().rev() {
        if let Some(entry) = scope.get(name) {
            return *entry;
        }
    }
    None
}

pub(super) fn finalize_batch_size(fact: &mut DynamoOperationFact, accum: &BuilderAccum) {
    if !matches!(
        fact.operation,
        DynamoOpKind::BatchGetItem | DynamoOpKind::BatchWriteItem
    ) {
        return;
    }
    let has_unknown_table_count = accum.request_item_tables.values().any(Option::is_none);
    let min_sum: usize = accum.request_item_tables.values().flatten().copied().sum();
    if !accum.dynamic_request_items
        && !has_unknown_table_count
        && !accum.request_item_tables.is_empty()
    {
        fact.batch_size = StaticValue::Known(min_sum);
        fact.batch_min_size = None;
    } else if accum.dynamic_request_items || has_unknown_table_count {
        fact.batch_size = StaticValue::Unknown;
        fact.batch_min_size = (min_sum > 0).then_some(min_sum);
    }
}
