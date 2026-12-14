use super::super::{
    resolution::{condition_input_value, input_name, secret_name},
    EnvironmentState, SecretState, StaticValue,
};
use crate::workflow::expressions::complete_literal_expression_value;
use serde_yaml::Value;
use std::collections::BTreeMap;

pub(super) fn values(
    value: Option<&Value>,
    secrets: &SecretState,
    inputs: &crate::workflow::conditions::InputState,
    environment: &EnvironmentState,
) -> BTreeMap<String, StaticValue> {
    value
        .and_then(Value::as_mapping)
        .into_iter()
        .flatten()
        .filter_map(|(name, raw_value)| {
            Some((
                name.as_str()?.to_lowercase(),
                environment_value(raw_value, secrets, inputs, environment),
            ))
        })
        .collect()
}

pub(super) fn environment_value(
    value: &Value,
    secrets: &SecretState,
    inputs: &crate::workflow::conditions::InputState,
    environment: &EnvironmentState,
) -> StaticValue {
    match value {
        Value::Bool(value) => StaticValue::String(value.to_string()),
        Value::Number(value) => StaticValue::String(value.to_string()),
        Value::String(value) if !value.contains("${{") => StaticValue::String(value.clone()),
        Value::String(value) => secret_name(value)
            .map(|name| {
                secrets
                    .value(name)
                    .unwrap_or_else(|| StaticValue::String(String::new()))
            })
            .or_else(|| complete_literal_expression_value(value).map(string_value))
            .or_else(|| expression_input_value(value, inputs, environment).map(string_static_value))
            .or_else(|| {
                super::super::resolve_static_interpolations(value, inputs, environment)
                    .map(StaticValue::String)
            })
            .unwrap_or(StaticValue::Unknown),
        Value::Null | Value::Sequence(_) | Value::Mapping(_) | Value::Tagged(_) => {
            StaticValue::Unknown
        }
    }
}

fn expression_input_value(
    value: &str,
    inputs: &crate::workflow::conditions::InputState,
    environment: &EnvironmentState,
) -> Option<StaticValue> {
    let expression = value.trim().strip_prefix("${{")?.strip_suffix("}}")?.trim();
    if let Some(name) = input_name(expression) {
        return Some(
            inputs
                .get(&name.to_lowercase())
                .cloned()
                // GitHub resolves a missing input in an environment value to
                // the empty string, rather than preserving condition false.
                .unwrap_or_else(|| StaticValue::String(String::new())),
        );
    }
    crate::workflow::conditions::static_values::complete_expression_static_value_with_environment(
        value,
        inputs,
        environment,
    )
    .or_else(|| condition_input_value(expression, inputs, environment))
}

pub(super) fn string_value(value: Value) -> StaticValue {
    match value {
        Value::Bool(value) => StaticValue::String(value.to_string()),
        Value::Number(value) => StaticValue::String(value.to_string()),
        Value::String(value) => StaticValue::String(value),
        Value::Null => StaticValue::String(String::new()),
        Value::Sequence(_) | Value::Mapping(_) | Value::Tagged(_) => StaticValue::Invalid,
    }
}

fn string_static_value(value: StaticValue) -> StaticValue {
    match value {
        StaticValue::Bool(value) => StaticValue::String(value.to_string()),
        StaticValue::Number(value) | StaticValue::String(value) => StaticValue::String(value),
        StaticValue::Null => StaticValue::String(String::new()),
        StaticValue::Sequence(_)
        | StaticValue::Mapping
        | StaticValue::MatrixMapping(_)
        | StaticValue::NonStringable
        | StaticValue::Invalid => value,
        StaticValue::Unknown => StaticValue::Unknown,
    }
}
