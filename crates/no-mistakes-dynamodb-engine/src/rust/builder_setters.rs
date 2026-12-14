use super::builder::{eval_rust_str, ChainStep};
use super::builder_batch::{
    count_keys_or_writes, count_vec_expr, eval_attr_s, extract_transact_target,
    extract_transact_vec,
};
use crate::facts::{DynamoOperationFact, StaticValue};
use std::collections::BTreeSet;

pub(super) fn apply_structured_setter(
    name: &str,
    chain_step: &ChainStep<'_>,
    fact: &mut DynamoOperationFact,
    attrs: &mut BTreeSet<String>,
    dynamic_item: &mut bool,
    request_items_count: &mut usize,
    transact_count: &mut usize,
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
                if let Some(val) = lit {
                    fact.written_string_attributes.insert(k.clone(), val);
                }
                attrs.insert(k);
            } else {
                *dynamic_item = true;
            }
        }
        "set_item" | "set_key" => *dynamic_item = true,
        "request_items" => {
            if let Some(t) = args.first().and_then(|e| eval_rust_str(e)) {
                if fact.table == StaticValue::Unknown {
                    fact.table = StaticValue::Known(t);
                }
            }
            match args.get(1).and_then(|e| count_keys_or_writes(e)) {
                Some(c) => *request_items_count += c,
                None => fact.unresolved_builder = true,
            }
        }
        "set_request_items" => fact.unresolved_builder = true,
        "transact_items" => {
            *transact_count += 1;
            if let Some(arg0) = args.first() {
                fact.transaction_targets
                    .push(extract_transact_target(arg0, *line));
            }
        }
        "set_transact_items" => {
            if let Some(targets) = args.first().and_then(|e| extract_transact_vec(e)) {
                fact.batch_size = StaticValue::Known(targets.len());
                fact.transaction_targets.extend(targets);
            } else if let Some(len) = args.first().and_then(|e| count_vec_expr(e)) {
                fact.batch_size = StaticValue::Known(len);
            } else {
                fact.unresolved_builder = true;
            }
        }
        _ => {}
    }
}
