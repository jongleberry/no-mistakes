//! Command input fields that hold one value.

use super::literals::StaticExpr;
use crate::facts::{DynamoOperationFact, StaticValue};

pub(super) fn apply_scalar_field(
    key: &str,
    val: &StaticExpr,
    fact: &mut DynamoOperationFact,
) -> bool {
    match key {
        "TableName" => {
            fact.possible_tables.clear();
            set_known_str(val, &mut fact.table, &mut fact.unresolved_builder);
        }
        "IndexName" => {
            fact.index_name_uncertain = false;
            if matches!(val, StaticExpr::Undefined | StaticExpr::WrittenElsewhere) {
                fact.index_name_specified = false;
                fact.index_name = StaticValue::Unknown;
            } else {
                fact.index_name_specified = true;
                set_known_str(val, &mut fact.index_name, &mut fact.unresolved_builder);
            }
        }
        "ConsistentRead" => {
            fact.consistent_read_uncertain = !matches!(
                val,
                StaticExpr::Bool(_) | StaticExpr::Undefined | StaticExpr::WrittenElsewhere
            );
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
            // Any other value can send a filter, even one that may be absent.
            fact.filter_expression_present = !matches!(
                val,
                StaticExpr::Str(_) | StaticExpr::Undefined | StaticExpr::Null
            );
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
