use super::literals::StaticExpr;
use crate::facts::{DynamoOperationFact, DynamoTransactionTarget, StaticValue};

pub(super) fn extract_request_items(val: &StaticExpr, fact: &mut DynamoOperationFact) {
    let StaticExpr::Object {
        fields, has_spread, ..
    } = val
    else {
        fact.unresolved_builder = true;
        return;
    };
    if *has_spread {
        fact.unresolved_builder = true;
        return;
    }
    let mut total = 0usize;
    let mut first_table: Option<String> = None;
    for (table, entry) in fields {
        if first_table.is_none() {
            first_table = Some(table.clone());
        }
        match entry {
            StaticExpr::Array {
                items,
                has_spread: false,
            } => total += items.len(),
            StaticExpr::Object { fields: inner, .. } => {
                let mut found = false;
                for (k, v) in inner {
                    if k == "Keys" {
                        if let StaticExpr::Array {
                            items,
                            has_spread: false,
                        } = v
                        {
                            total += items.len();
                            found = true;
                        }
                    }
                }
                if !found {
                    fact.unresolved_builder = true;
                    return;
                }
            }
            _ => {
                fact.unresolved_builder = true;
                return;
            }
        }
    }
    if let Some(t) = first_table {
        if fact.table == StaticValue::Unknown {
            fact.table = StaticValue::Known(t);
        }
    }
    fact.batch_size = StaticValue::Known(total);
}

pub(super) fn extract_transact_items(val: &StaticExpr, fact: &mut DynamoOperationFact) {
    let StaticExpr::Array { items, has_spread } = val else {
        fact.unresolved_builder = true;
        return;
    };
    if *has_spread {
        fact.unresolved_builder = true;
        return;
    }
    fact.batch_size = StaticValue::Known(items.len());
    for item in items {
        let StaticExpr::Object { fields, .. } = item else {
            continue;
        };
        for (op_name, inner) in fields {
            if !matches!(
                op_name.as_str(),
                "Put" | "Update" | "Delete" | "ConditionCheck" | "Get"
            ) {
                continue;
            }
            fact.transaction_targets
                .push(extract_single_transact_target(inner, fact.line));
        }
    }
}

fn extract_single_transact_target(val: &StaticExpr, line: usize) -> DynamoTransactionTarget {
    let StaticExpr::Object { fields, .. } = val else {
        return DynamoTransactionTarget {
            table: StaticValue::Unknown,
            key_fingerprint: StaticValue::Unknown,
            line,
        };
    };
    let mut table = StaticValue::Unknown;
    let mut key_fingerprint = StaticValue::Unknown;
    for (k, v) in fields {
        if k == "TableName" {
            if let StaticExpr::Str(t) = v {
                table = StaticValue::Known(t.clone());
            }
        } else if k == "Key" || k == "Item" {
            if let StaticExpr::Object {
                raw_fingerprint: Some(fp),
                ..
            } = v
            {
                key_fingerprint = StaticValue::Known(fp.clone());
            }
        }
    }
    DynamoTransactionTarget {
        table,
        key_fingerprint,
        line,
    }
}
