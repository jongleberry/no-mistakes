use super::batch_expr::{extract_request_items, extract_transact_items};
use super::literals::{capture_static_expr, extract_attr_s, ConstBindings, StaticExpr};
use crate::facts::{DynamoOperationFact, StaticValue};
use oxc_ast::ast::Expression;
use std::collections::BTreeSet;

/// Populate `DynamoOperationFact` fields from a TS SDK command input expression.
pub fn populate_command_input(
    expr: &Expression<'_>,
    _source: &str,
    bindings: &ConstBindings,
    fact: &mut DynamoOperationFact,
) {
    let captured = capture_static_expr(expr, bindings);
    populate_from_static_expr(captured, fact);
}

/// Populate `DynamoOperationFact` fields from an already-captured `StaticExpr`.
pub fn populate_from_static_expr(captured: StaticExpr, fact: &mut DynamoOperationFact) {
    let StaticExpr::Object {
        fields, has_spread, ..
    } = captured
    else {
        fact.unresolved_builder = true;
        return;
    };
    if has_spread {
        fact.unresolved_builder = true;
    }

    let mut written_attrs = BTreeSet::new();
    let mut has_dynamic_write_shape = has_spread;

    for (key, val) in fields {
        if !apply_scalar_field(key.as_str(), &val, fact) {
            apply_structured_field(
                key.as_str(),
                val,
                fact,
                &mut written_attrs,
                &mut has_dynamic_write_shape,
            );
        }
    }

    if !has_dynamic_write_shape && !written_attrs.is_empty() && fact.operation.is_single_keyed() {
        fact.written_attributes = StaticValue::Known(written_attrs);
    }
}

fn apply_scalar_field(key: &str, val: &StaticExpr, fact: &mut DynamoOperationFact) -> bool {
    match key {
        "TableName" => set_known_str(val, &mut fact.table, &mut fact.unresolved_builder),
        "IndexName" => {
            if matches!(val, StaticExpr::Undefined) {
                fact.index_name_specified = false;
                fact.index_name = StaticValue::Unknown;
            } else {
                fact.index_name_specified = true;
                set_known_str(val, &mut fact.index_name, &mut fact.unresolved_builder);
            }
        }
        "ConsistentRead" => {
            if let StaticExpr::Bool(b) = val {
                fact.consistent_read = StaticValue::Known(*b);
            }
        }
        "KeyConditionExpression" => set_known_str(
            val,
            &mut fact.key_condition_expression,
            &mut fact.unresolved_builder,
        ),
        "FilterExpression" => {
            if let StaticExpr::Str(s) = val {
                fact.filter_expression = StaticValue::Known(s.clone());
            }
        }
        "Limit" => {
            if let StaticExpr::Num(n) = val {
                fact.limit = StaticValue::Known(*n);
            }
        }
        _ => return false,
    }
    true
}

fn set_known_str(val: &StaticExpr, dst: &mut StaticValue<String>, unresolved: &mut bool) {
    match val {
        StaticExpr::Str(s) => *dst = StaticValue::Known(s.clone()),
        _ => *unresolved = true,
    }
}

fn apply_structured_field(
    key: &str,
    val: StaticExpr,
    fact: &mut DynamoOperationFact,
    written_attrs: &mut BTreeSet<String>,
    has_dynamic_write_shape: &mut bool,
) {
    match key {
        "ExpressionAttributeNames" => {
            if let StaticExpr::Object { fields: map, .. } = val {
                for (k, v) in map {
                    if let StaticExpr::Str(s) = v {
                        fact.expression_attribute_names.insert(k, s);
                    }
                }
            }
        }
        "RequestItems" => extract_request_items(&val, fact),
        "TransactItems" => extract_transact_items(&val, fact),
        "Item" | "Key" => {
            if let StaticExpr::Object {
                fields: attrs,
                has_spread: false,
                pk_literal,
                ..
            } = val
            {
                for (attr, attr_val) in attrs {
                    if let Some(lit) = extract_attr_s(&attr_val) {
                        fact.written_string_attributes.insert(attr.clone(), lit);
                    }
                    written_attrs.insert(attr);
                }
                if fact.partition_key_literal.is_none() {
                    fact.partition_key_literal = pk_literal;
                }
            } else {
                *has_dynamic_write_shape = true;
            }
        }
        _ => {}
    }
}
