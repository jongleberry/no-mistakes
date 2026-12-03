use super::values_equal;
use crate::codebase::rules::github_actions_runner_policy::matrix::{
    scalar_string, LookupBudget, LookupError,
};
use serde_yaml::Value;

pub(in crate::codebase::rules::github_actions_runner_policy::matrix_expand) fn static_axis_conflict(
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
    Ok(if scalar_keys {
        shared_value_conflicts(left, right)
    } else {
        !values_equal(left, right)
    })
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
        Value::Tagged(_) => Ok(false),
        _ => Ok(true),
    }
}

fn shared_value_conflicts(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Mapping(left), Value::Mapping(right)) => left.iter().any(|(key, value)| {
            right
                .get(key)
                .is_some_and(|other| shared_value_conflicts(value, other))
        }),
        (Value::Sequence(left), Value::Sequence(right)) => {
            left.len() != right.len()
                || left
                    .iter()
                    .zip(right)
                    .any(|(a, b)| shared_value_conflicts(a, b))
        }
        _ => !values_equal(left, right),
    }
}
