use super::values_equal;
use crate::runner_policy::matrix::{scalar_string, LookupBudget, LookupError};
use crate::runner_policy::workflow_yaml::{is_literal_merge_like_key, key_as_str};
use rustc_hash::FxHashMap;
use serde_yaml::{Mapping, Value};

pub(in crate::runner_policy::matrix_expand) fn static_axis_conflict(
    left: &Value,
    right: &Value,
    lookups: &mut LookupBudget,
) -> Result<bool, LookupError> {
    let mut scalar_keys = false;
    if !charge_static(left, lookups, 0, &mut scalar_keys)?
        || !charge_static(right, lookups, 0, &mut scalar_keys)?
    {
        return Ok(false);
    }
    Ok(filter_conflicts(left, right, scalar_keys))
}

fn charge_static(
    value: &Value,
    lookups: &mut LookupBudget,
    depth: usize,
    scalar_keys: &mut bool,
) -> Result<bool, LookupError> {
    if depth >= 128 {
        return Ok(false);
    }
    lookups.examine(1)?;
    match value {
        Value::String(text) => {
            lookups.examine(text.len())?;
            Ok(!text.contains("${{"))
        }
        Value::Sequence(items) => {
            for item in items {
                if !charge_static(item, lookups, depth + 1, scalar_keys)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Value::Mapping(map) => {
            for (key, item) in map {
                match key {
                    Value::String(name) if name != "<<" => {}
                    key if is_literal_merge_like_key(key) => {}
                    Value::Bool(_) => *scalar_keys = true,
                    Value::Number(_) if scalar_string(key).is_some() => *scalar_keys = true,
                    _ => return Ok(false),
                }
                if !charge_static(key, lookups, depth + 1, scalar_keys)?
                    || !charge_static(item, lookups, depth + 1, scalar_keys)?
                {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Value::Tagged(_) if is_literal_merge_like_key(value) => {
            lookups.examine(2)?;
            Ok(true)
        }
        Value::Tagged(_) => Ok(false),
        _ => Ok(true),
    }
}

#[derive(Hash, PartialEq, Eq)]
enum FoldedKey<'a> {
    Str(String),
    Other(&'a Value),
}

fn folded_key(key: &Value) -> FoldedKey<'_> {
    match key_as_str(key) {
        Some(text) => FoldedKey::Str(text.to_ascii_lowercase()),
        None => FoldedKey::Other(key),
    }
}

fn filter_conflicts(left: &Value, right: &Value, scalar_keys: bool) -> bool {
    match (left, right) {
        (Value::Mapping(left), Value::Mapping(right)) => {
            mapping_conflicts(left, right, scalar_keys)
        }
        (Value::Sequence(left), Value::Sequence(right)) => {
            left.len() != right.len()
                || left
                    .iter()
                    .zip(right)
                    .any(|(a, b)| filter_conflicts(a, b, scalar_keys))
        }
        _ => !values_equal(left, right),
    }
}

fn mapping_conflicts(left: &Mapping, right: &Mapping, scalar_keys: bool) -> bool {
    let mut index: FxHashMap<FoldedKey<'_>, Option<&Value>> = FxHashMap::default();
    for (key, value) in left {
        index
            .entry(folded_key(key))
            .and_modify(|slot| *slot = None)
            .or_insert(Some(value));
    }
    right
        .iter()
        .any(|(key, value)| match index.get(&folded_key(key)) {
            Some(Some(original)) => filter_conflicts(original, value, scalar_keys),
            Some(None) => false,
            None => !scalar_keys,
        })
}
