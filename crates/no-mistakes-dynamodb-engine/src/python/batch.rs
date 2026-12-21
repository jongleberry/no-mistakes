use super::syntax::{attr_scalar_fingerprint, attr_string_value, line_number, str_literal};
use crate::facts::{DynamoOperationFact, DynamoTransactionTarget, StaticValue};
use ruff_python_ast::{Expr, ExprDict};
use ruff_text_size::Ranged;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn extract_item_or_key_attrs(expr: &Expr, op: &mut DynamoOperationFact) {
    let Expr::Dict(dict) = expr else {
        op.written_attributes = StaticValue::Unknown;
        return;
    };
    let mut attrs = BTreeSet::new();
    for item in &dict.items {
        let Some(key_expr) = &item.key else {
            op.written_attributes = StaticValue::Unknown;
            op.written_string_attributes.clear();
            return;
        };
        let Some(key) = str_literal(key_expr) else {
            op.written_attributes = StaticValue::Unknown;
            op.written_string_attributes.clear();
            return;
        };
        if let Some(val) = attr_string_value(&item.value) {
            op.written_string_attributes.insert(key.clone(), val);
        }
        attrs.insert(key);
    }
    op.written_attributes = StaticValue::Known(attrs);
}

pub(super) fn extract_batch_get_size(expr: &Expr) -> StaticValue<usize> {
    let Expr::Dict(dict) = expr else {
        return StaticValue::Unknown;
    };
    let mut total = 0usize;
    for item in &dict.items {
        if item.key.is_none() {
            return StaticValue::Unknown;
        }
        let Expr::Dict(inner) = &item.value else {
            return StaticValue::Unknown;
        };
        let Some(keys_expr) = dict_entry(inner, "Keys") else {
            return StaticValue::Unknown;
        };
        let Some(len) = list_len(keys_expr) else {
            return StaticValue::Unknown;
        };
        total += len;
    }
    StaticValue::Known(total)
}

pub(super) fn extract_batch_write_size(expr: &Expr) -> StaticValue<usize> {
    let Expr::Dict(dict) = expr else {
        return StaticValue::Unknown;
    };
    let mut total = 0usize;
    for item in &dict.items {
        if item.key.is_none() {
            return StaticValue::Unknown;
        }
        let Some(len) = list_len(&item.value) else {
            return StaticValue::Unknown;
        };
        total += len;
    }
    StaticValue::Known(total)
}

pub(super) fn extract_transact_items(
    expr: &Expr,
    source: &str,
) -> (StaticValue<usize>, Vec<DynamoTransactionTarget>) {
    let elements = match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        _ => return (StaticValue::Unknown, Vec::new()),
    };
    let has_starred = elements.iter().any(|e| matches!(e, Expr::Starred(_)));
    let size = if has_starred {
        StaticValue::Unknown
    } else {
        StaticValue::Known(elements.len())
    };
    let mut targets = Vec::new();
    for elt in elements {
        if let Some(target) = extract_transact_target(elt, source) {
            targets.push(target);
        }
    }
    (size, targets)
}

fn extract_transact_target(expr: &Expr, source: &str) -> Option<DynamoTransactionTarget> {
    let Expr::Dict(dict) = expr else {
        return None;
    };
    if dict.items.len() != 1 {
        return None;
    }
    let item = &dict.items[0];
    let action = str_literal(item.key.as_ref()?)?;
    if !matches!(
        action.as_str(),
        "Put" | "Update" | "Delete" | "ConditionCheck" | "Get"
    ) {
        return None;
    }
    let Expr::Dict(inner) = &item.value else {
        return None;
    };
    let is_item = action == "Put";
    let table = dict_entry(inner, "TableName")
        .and_then(str_literal)
        .map_or(StaticValue::Unknown, StaticValue::Known);
    let (attributes, has_unknown) = match dict_entry(inner, if is_item { "Item" } else { "Key" }) {
        Some(Expr::Dict(map)) => extract_attr_map(map),
        _ => (BTreeMap::new(), true),
    };
    let key_fingerprint = if has_unknown || attributes.is_empty() {
        StaticValue::Unknown
    } else {
        serde_json::to_string(&attributes)
            .map(StaticValue::Known)
            .unwrap_or(StaticValue::Unknown)
    };
    Some(DynamoTransactionTarget {
        table,
        key_fingerprint,
        line: line_number(source, expr.range().start().to_u32()),
        attributes,
        is_item,
    })
}

fn extract_attr_map(dict: &ExprDict) -> (BTreeMap<String, String>, bool) {
    let mut attrs = BTreeMap::new();
    let mut has_unknown = false;
    for item in &dict.items {
        let Some(key_expr) = &item.key else {
            attrs.clear();
            return (attrs, true);
        };
        let Some(key) = str_literal(key_expr) else {
            attrs.clear();
            return (attrs, true);
        };
        match attr_scalar_fingerprint(&item.value) {
            Some(val) => {
                attrs.insert(key, val);
            }
            None => {
                attrs.remove(&key);
                has_unknown = true;
            }
        }
    }
    (attrs, has_unknown)
}

fn dict_entry<'a>(dict: &'a ExprDict, name: &str) -> Option<&'a Expr> {
    dict.items
        .iter()
        .find(|item| item.key.as_ref().and_then(str_literal).as_deref() == Some(name))
        .map(|item| &item.value)
}

fn list_len(expr: &Expr) -> Option<usize> {
    match expr {
        Expr::List(list) if !list.elts.iter().any(|e| matches!(e, Expr::Starred(_))) => {
            Some(list.elts.len())
        }
        Expr::Tuple(tuple) if !tuple.elts.iter().any(|e| matches!(e, Expr::Starred(_))) => {
            Some(tuple.elts.len())
        }
        _ => None,
    }
}
