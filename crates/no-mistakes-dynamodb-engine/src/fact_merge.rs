//! Joins what two paths know about one operation.

use crate::facts::{DynamoOperationFact, DynamoTransactionTarget, StaticValue};
use std::collections::BTreeSet;

fn keep_if_eq<T: PartialEq>(target: &mut StaticValue<T>, other: &StaticValue<T>) {
    if target != other {
        *target = StaticValue::Unknown;
    }
}

fn known_table_set(fact: &DynamoOperationFact) -> Option<BTreeSet<String>> {
    if let Some(table) = fact.table.known() {
        return Some(BTreeSet::from([table.clone()]));
    }
    (!fact.possible_tables.is_empty()).then(|| fact.possible_tables.clone())
}

fn merge_tables(fact: &mut DynamoOperationFact, other: &DynamoOperationFact) {
    match (known_table_set(fact), known_table_set(other)) {
        (Some(mut a), Some(b)) => {
            a.extend(b);
            if a.len() == 1 {
                fact.table = StaticValue::Known(a.into_iter().next().expect("single table"));
                fact.possible_tables.clear();
            } else {
                fact.table = StaticValue::Unknown;
                fact.possible_tables = a;
            }
        }
        _ => {
            fact.table = StaticValue::Unknown;
            fact.possible_tables.clear();
        }
    }
}

fn branch_lists(fact: &DynamoOperationFact) -> Vec<Vec<DynamoTransactionTarget>> {
    if !fact.transaction_target_branches.is_empty() {
        fact.transaction_target_branches.clone()
    } else {
        vec![fact.transaction_targets.clone()]
    }
}

fn merge_tx_branches(
    ex_fact: &DynamoOperationFact,
    new_fact: &DynamoOperationFact,
) -> (Vec<Vec<DynamoTransactionTarget>>, bool) {
    let mut combined = Vec::new();
    let mut truncated =
        ex_fact.transaction_branches_truncated || new_fact.transaction_branches_truncated;
    for list in branch_lists(ex_fact)
        .into_iter()
        .chain(branch_lists(new_fact))
    {
        if !combined.contains(&list) {
            if combined.len() >= 16 {
                truncated = true;
                break;
            }
            combined.push(list);
        }
    }
    (combined, truncated)
}

fn merge_tx_targets(targets: &mut Vec<DynamoTransactionTarget>, other: &[DynamoTransactionTarget]) {
    let mut rem: Vec<&DynamoTransactionTarget> = other.iter().collect();
    targets.retain(|t| {
        rem.iter()
            .position(|c| t.same_key_as(c))
            .map(|i| rem.swap_remove(i))
            .is_some()
    });
}

/// Both facts describe the same operation. A field keeps its value only when
/// the two paths agree on it. The caller joins the written attributes, because
/// each language keeps them in a different way until the operation is sent.
pub(crate) fn merge_facts(
    ex_fact: &DynamoOperationFact,
    new_fact: &DynamoOperationFact,
) -> DynamoOperationFact {
    let mut fact = ex_fact.clone();
    merge_tables(&mut fact, new_fact);
    keep_if_eq(&mut fact.index_name, &new_fact.index_name);
    fact.index_name_specified &= new_fact.index_name_specified;
    fact.index_name_uncertain |= new_fact.index_name_uncertain
        || (ex_fact.index_name_specified != new_fact.index_name_specified);
    fact.consistent_read_uncertain |= new_fact.consistent_read_uncertain
        || (fact.consistent_read != new_fact.consistent_read
            && [&fact.consistent_read, &new_fact.consistent_read]
                .contains(&&StaticValue::Known(true)));
    keep_if_eq(&mut fact.consistent_read, &new_fact.consistent_read);
    keep_if_eq(
        &mut fact.key_condition_expression,
        &new_fact.key_condition_expression,
    );
    keep_if_eq(&mut fact.filter_expression, &new_fact.filter_expression);
    // A filter that one path adds may be sent.
    fact.filter_expression_present |= new_fact.filter_expression_present
        || ex_fact.filter_expression != new_fact.filter_expression;
    fact.expression_attribute_names
        .retain(|k, v| new_fact.expression_attribute_names.get(k) == Some(v));
    fact.expression_attribute_names_uncertain |= new_fact.expression_attribute_names_uncertain
        || ex_fact.expression_attribute_names != new_fact.expression_attribute_names;
    merge_tx_targets(&mut fact.transaction_targets, &new_fact.transaction_targets);
    let (branches, truncated) = merge_tx_branches(ex_fact, new_fact);
    fact.transaction_target_branches = branches;
    fact.transaction_branches_truncated = truncated;
    keep_if_eq(&mut fact.limit, &new_fact.limit);
    keep_if_eq(&mut fact.batch_size, &new_fact.batch_size);
    fact.batch_min_size = match (fact.batch_min_size, new_fact.batch_min_size) {
        (Some(a), Some(b)) => Some(a.min(b)),
        _ => None,
    };
    if fact.partition_key_literal != new_fact.partition_key_literal {
        fact.partition_key_literal = None;
    }
    fact.unresolved_builder |= new_fact.unresolved_builder;
    fact
}
