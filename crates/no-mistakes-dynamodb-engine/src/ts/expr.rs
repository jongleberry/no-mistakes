use super::batch_expr::{extract_request_items, extract_transact_items};
use super::literals::{
    capture_static_expr, extract_attr_s, ConstBindings, ObjectEntry, StaticExpr,
};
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
    let StaticExpr::Object { entries, .. } = captured else {
        fact.unresolved_builder = true;
        return;
    };

    let mut written_attrs = BTreeSet::new();
    let mut has_dynamic_write_shape = false;

    for entry in entries {
        match entry {
            ObjectEntry::DynamicSpread => {
                fact.unresolved_builder = true;
                has_dynamic_write_shape = true;
                reset_fact_fields(fact, &mut written_attrs);
            }
            ObjectEntry::Prop(key, val) => {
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
        }
    }

    if !has_dynamic_write_shape && !written_attrs.is_empty() && fact.operation.is_single_keyed() {
        fact.written_attributes = StaticValue::Known(written_attrs);
    }
}

fn reset_fact_fields(fact: &mut DynamoOperationFact, written_attrs: &mut BTreeSet<String>) {
    fact.table = StaticValue::Unknown;
    fact.possible_tables.clear();
    fact.index_name = StaticValue::Unknown;
    fact.index_name_specified = false;
    fact.index_name_uncertain = true;
    fact.consistent_read = StaticValue::Unknown;
    fact.consistent_read_uncertain = true;
    fact.key_condition_expression = StaticValue::Unknown;
    fact.filter_expression = StaticValue::Unknown;
    fact.expression_attribute_names.clear();
    fact.expression_attribute_names_uncertain = true;
    fact.limit = StaticValue::Unknown;
    fact.batch_size = StaticValue::Unknown;
    fact.batch_min_size = None;
    fact.transaction_targets.clear();
    fact.transaction_target_branches.clear();
    fact.written_string_attributes.clear();
    fact.partition_key_literal = None;
    written_attrs.clear();
}

fn apply_scalar_field(key: &str, val: &StaticExpr, fact: &mut DynamoOperationFact) -> bool {
    match key {
        "TableName" => {
            fact.possible_tables.clear();
            set_known_str(val, &mut fact.table, &mut fact.unresolved_builder);
        }
        "IndexName" => {
            fact.index_name_uncertain = false;
            if matches!(val, StaticExpr::Undefined) {
                fact.index_name_specified = false;
                fact.index_name = StaticValue::Unknown;
            } else {
                fact.index_name_specified = true;
                set_known_str(val, &mut fact.index_name, &mut fact.unresolved_builder);
            }
        }
        "ConsistentRead" => {
            fact.consistent_read_uncertain =
                !matches!(val, StaticExpr::Bool(_) | StaticExpr::Undefined);
            fact.consistent_read = match val {
                StaticExpr::Bool(b) => StaticValue::Known(*b),
                _ => StaticValue::Unknown,
            };
        }
        "KeyConditionExpression" => set_known_str(
            val,
            &mut fact.key_condition_expression,
            &mut fact.unresolved_builder,
        ),
        "FilterExpression" => {
            fact.filter_expression = match val {
                StaticExpr::Str(s) => StaticValue::Known(s.clone()),
                _ => StaticValue::Unknown,
            };
        }
        "Limit" => {
            fact.limit = match val {
                StaticExpr::Num(n) => StaticValue::Known(*n),
                _ => StaticValue::Unknown,
            };
        }
        _ => return false,
    }
    true
}

fn set_known_str(val: &StaticExpr, dst: &mut StaticValue<String>, unresolved: &mut bool) {
    match val {
        StaticExpr::Str(s) => *dst = StaticValue::Known(s.clone()),
        _ => {
            *dst = StaticValue::Unknown;
            *unresolved = true;
        }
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
            fact.expression_attribute_names.clear();
            let mut uncertain = !matches!(val, StaticExpr::Undefined | StaticExpr::Object { .. });
            if let StaticExpr::Object { entries: map, .. } = val {
                for entry in map {
                    match entry {
                        ObjectEntry::DynamicSpread => {
                            fact.expression_attribute_names.clear();
                            uncertain = true;
                        }
                        ObjectEntry::Prop(k, StaticExpr::Str(s)) => {
                            fact.expression_attribute_names.insert(k, s);
                        }
                        ObjectEntry::Prop(k, _) => {
                            fact.expression_attribute_names.remove(&k);
                            uncertain = true;
                        }
                    }
                }
            }
            fact.expression_attribute_names_uncertain = uncertain;
        }
        "RequestItems" => {
            fact.batch_size = StaticValue::Unknown;
            fact.batch_min_size = None;
            extract_request_items(&val, fact);
        }
        "TransactItems" => {
            fact.batch_size = StaticValue::Unknown;
            fact.batch_min_size = None;
            fact.transaction_targets.clear();
            fact.transaction_target_branches.clear();
            extract_transact_items(&val, fact);
        }
        "Item" | "Key" => {
            written_attrs.clear();
            fact.written_string_attributes.clear();
            fact.partition_key_literal = None;
            if let StaticExpr::Object {
                entries: attrs,
                has_spread: false,
                pk_literal,
            } = val
            {
                *has_dynamic_write_shape = false;
                for entry in attrs {
                    let ObjectEntry::Prop(attr, attr_val) = entry else {
                        continue;
                    };
                    if let Some(lit) = extract_attr_s(&attr_val) {
                        fact.written_string_attributes.insert(attr.clone(), lit);
                    }
                    written_attrs.insert(attr);
                }
                fact.partition_key_literal = pk_literal;
            } else {
                *has_dynamic_write_shape = true;
            }
        }
        _ => {}
    }
}
