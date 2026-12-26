use super::literals::{ObjectEntry, StaticExpr};
use crate::facts::{DynamoOperationFact, DynamoTransactionTarget, StaticValue};
use std::collections::BTreeMap;

pub(super) fn canonical_fingerprint(val: &StaticExpr) -> Option<String> {
    static_expr_to_json(val).and_then(|json| serde_json::to_string(&json).ok())
}

fn static_expr_to_json(val: &StaticExpr) -> Option<serde_json::Value> {
    match val {
        StaticExpr::Str(s) => Some(serde_json::Value::String(s.clone())),
        StaticExpr::Bool(b) => Some(serde_json::Value::Bool(*b)),
        StaticExpr::Num(n) => Some(serde_json::Value::Number((*n).into())),
        StaticExpr::Array {
            items,
            has_spread: false,
        } => items
            .iter()
            .map(static_expr_to_json)
            .collect::<Option<Vec<_>>>()
            .map(serde_json::Value::Array),
        StaticExpr::Object {
            entries,
            has_spread: false,
            ..
        } => {
            let mut sorted = BTreeMap::new();
            for entry in entries {
                let ObjectEntry::Prop(k, v) = entry else {
                    return None;
                };
                sorted.insert(k.clone(), static_expr_to_json(v)?);
            }
            Some(serde_json::Value::Object(sorted.into_iter().collect()))
        }
        _ => None,
    }
}

fn extract_table_batch_count(entries: &[ObjectEntry]) -> Option<usize> {
    for entry in entries.iter().rev() {
        match entry {
            ObjectEntry::DynamicSpread | ObjectEntry::Choice(_) => return None,
            ObjectEntry::Prop(
                k,
                StaticExpr::Array {
                    items,
                    has_spread: false,
                },
            ) if k == "Keys" => return Some(items.len()),
            ObjectEntry::Prop(k, _) if k == "Keys" => return None,
            ObjectEntry::Prop(_, _) => {}
        }
    }
    None
}

pub(super) fn extract_request_items(val: &StaticExpr, fact: &mut DynamoOperationFact) {
    let StaticExpr::Object {
        entries,
        has_spread: false,
        ..
    } = val
    else {
        fact.unresolved_builder = true;
        return;
    };
    let mut table_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut first_table: Option<String> = None;
    for entry in entries {
        let ObjectEntry::Prop(table, val_entry) = entry else {
            fact.unresolved_builder = true;
            return;
        };
        if first_table.is_none() {
            first_table = Some(table.clone());
        }
        let count = match val_entry {
            StaticExpr::Array {
                items,
                has_spread: false,
            } => Some(items.len()),
            StaticExpr::Object { entries: inner, .. } => extract_table_batch_count(inner),
            _ => None,
        };
        let Some(count) = count else {
            fact.unresolved_builder = true;
            return;
        };
        table_counts.insert(table.clone(), count);
    }
    if let Some(t) = first_table {
        if fact.table == StaticValue::Unknown {
            fact.table = StaticValue::Known(t);
        }
    }
    fact.batch_size = StaticValue::Known(table_counts.values().sum());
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
        let StaticExpr::Object { entries, .. } = item else {
            continue;
        };
        let mut target: Option<DynamoTransactionTarget> = None;
        for entry in entries {
            match entry {
                ObjectEntry::DynamicSpread | ObjectEntry::Choice(_) => target = None,
                ObjectEntry::Prop(op_name, inner)
                    if matches!(
                        op_name.as_str(),
                        "Put" | "Update" | "Delete" | "ConditionCheck" | "Get"
                    ) =>
                {
                    target = Some(extract_single_transact_target(inner, fact.line));
                }
                ObjectEntry::Prop(_, _) => {}
            }
        }
        if let Some(t) = target {
            fact.transaction_targets.push(t);
        }
    }
}

fn extract_single_transact_target(val: &StaticExpr, line: usize) -> DynamoTransactionTarget {
    let StaticExpr::Object { entries, .. } = val else {
        return DynamoTransactionTarget {
            table: StaticValue::Unknown,
            key_fingerprint: StaticValue::Unknown,
            line,
            attributes: BTreeMap::new(),
            is_item: false,
        };
    };
    let mut table = StaticValue::Unknown;
    let mut key_fingerprint = StaticValue::Unknown;
    let mut attributes = BTreeMap::new();
    let mut is_item = false;
    for entry in entries {
        match entry {
            ObjectEntry::DynamicSpread | ObjectEntry::Choice(_) => {
                table = StaticValue::Unknown;
                key_fingerprint = StaticValue::Unknown;
                attributes.clear();
                is_item = false;
            }
            ObjectEntry::Prop(k, v) if k == "TableName" => {
                table = match v {
                    StaticExpr::Str(t) => StaticValue::Known(t.clone()),
                    _ => StaticValue::Unknown,
                };
            }
            ObjectEntry::Prop(k, v) if k == "Key" || k == "Item" => {
                is_item = k == "Item";
                key_fingerprint =
                    canonical_fingerprint(v).map_or(StaticValue::Unknown, StaticValue::Known);
                attributes.clear();
                if let StaticExpr::Object { entries: inner, .. } = v {
                    for attr_entry in inner {
                        match attr_entry {
                            ObjectEntry::DynamicSpread | ObjectEntry::Choice(_) => {
                                attributes.clear();
                            }
                            ObjectEntry::Prop(a, av) => match canonical_fingerprint(av) {
                                Some(fp) => {
                                    attributes.insert(a.clone(), fp);
                                }
                                None => {
                                    attributes.remove(a);
                                }
                            },
                        }
                    }
                }
            }
            ObjectEntry::Prop(_, _) => {}
        }
    }
    DynamoTransactionTarget {
        table,
        key_fingerprint,
        line,
        attributes,
        is_item,
    }
}
