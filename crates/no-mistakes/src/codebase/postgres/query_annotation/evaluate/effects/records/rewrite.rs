use super::super::super::value::Values;
use super::super::super::Value;
use crate::fx::{FxHashMap, FxHashSet};

pub(super) fn rewrite_records(
    value: &Value,
    records: &FxHashSet<*const ()>,
    rewrites: &mut FxHashMap<*const (), Values>,
    containment: &mut FxHashMap<*const (), bool>,
) -> Value {
    match value {
        Value::Promise(inner) => Value::Promise(Box::new(rewrite_records(
            inner,
            records,
            rewrites,
            containment,
        ))),
        Value::Evaluated(inner, complete) => Value::Evaluated(
            Box::new(rewrite_records(inner, records, rewrites, containment)),
            *complete,
        ),
        Value::Aggregate(values) => {
            Value::Aggregate(rewrite_values(values, records, rewrites, containment))
        }
        Value::References(values) => {
            Value::References(rewrite_values(values, records, rewrites, containment))
        }
        Value::Object(values) => {
            Value::Object(rewrite_values(values, records, rewrites, containment))
        }
        Value::Record(values, keys) if records.contains(&values.identity()) => {
            Value::Object(rewrite_values(values, records, rewrites, containment))
        }
        Value::Record(values, keys) => Value::Record(
            rewrite_values(values, records, rewrites, containment),
            keys.clone(),
        ),
        Value::Joined(values) => {
            Value::Joined(rewrite_values(values, records, rewrites, containment))
        }
        Value::Possible(values) => {
            Value::Possible(rewrite_values(values, records, rewrites, containment))
        }
        _ => value.clone(),
    }
}

fn rewrite_values(
    values: &Values,
    records: &FxHashSet<*const ()>,
    rewrites: &mut FxHashMap<*const (), Values>,
    containment: &mut FxHashMap<*const (), bool>,
) -> Values {
    let identity = values.identity();
    if let Some(rewritten) = rewrites.get(&identity) {
        return rewritten.clone();
    }
    let rewritten = if contains_values(values, records, containment) {
        Values::from(
            values
                .iter()
                .map(|value| rewrite_records(value, records, rewrites, containment))
                .collect::<Vec<_>>(),
        )
    } else {
        values.clone()
    };
    rewrites.insert(identity, rewritten.clone());
    rewritten
}

fn contains_values(
    values: &Values,
    records: &FxHashSet<*const ()>,
    containment: &mut FxHashMap<*const (), bool>,
) -> bool {
    let identity = values.identity();
    if let Some(contained) = containment.get(&identity) {
        return *contained;
    }
    let contained = values
        .iter()
        .any(|value| contains_record(value, records, containment));
    containment.insert(identity, contained);
    contained
}

fn contains_record(
    value: &Value,
    records: &FxHashSet<*const ()>,
    containment: &mut FxHashMap<*const (), bool>,
) -> bool {
    match value {
        Value::Record(values, _) if records.contains(&values.identity()) => true,
        Value::Promise(inner) | Value::Evaluated(inner, _) => {
            contains_record(inner, records, containment)
        }
        Value::Aggregate(values)
        | Value::References(values)
        | Value::Object(values)
        | Value::Record(values, _)
        | Value::Joined(values)
        | Value::Possible(values) => contains_values(values, records, containment),
        _ => false,
    }
}
