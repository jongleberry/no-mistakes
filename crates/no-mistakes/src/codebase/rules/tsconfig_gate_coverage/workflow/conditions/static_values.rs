use super::{EnvironmentState, InputState, StaticValue};
use serde_yaml::Value;

pub(crate) fn complete_expression_static_string_value(
    value: &str,
    inputs: &InputState,
) -> Option<StaticValue> {
    complete_expression_static_value_with_environment(value, inputs, &EnvironmentState::default())
}

pub(crate) fn complete_expression_static_value_with_environment(
    value: &str,
    inputs: &InputState,
    environment: &EnvironmentState,
) -> Option<StaticValue> {
    let expression = value.trim().strip_prefix("${{")?.strip_suffix("}}")?.trim();
    super::super::expressions::complete_literal_expression_value(value)
        .map(static_yaml_value)
        .or_else(|| static_expression_value(expression, inputs, environment))
}

fn static_expression_value(
    expression: &str,
    inputs: &InputState,
    environment: &EnvironmentState,
) -> Option<StaticValue> {
    if super::resolution::github_event_name(expression) {
        return super::inputs::event_name_value(inputs);
    }
    if super::resolution::github_event_action(expression) {
        return super::inputs::event_action_value(inputs);
    }
    if super::resolution::github_workflow(expression) {
        return super::inputs::workflow_value(inputs);
    }
    if super::resolution::github_pull_request_merged(expression) {
        return super::inputs::pull_request_merged_value(inputs);
    }
    if super::resolution::github_ref(expression) {
        return inputs.get(super::inputs::REF_KEY).cloned();
    }
    if super::resolution::github_ref_name(expression) {
        return super::inputs::event_ref_name_value(inputs);
    }
    if super::resolution::github_ref_type(expression) {
        return super::inputs::event_ref_type_value(inputs);
    }
    if super::resolution::github_base_ref(expression) {
        return super::inputs::event_base_ref_value(inputs);
    }
    if let Some(name) = super::resolution::input_name(expression) {
        return Some(
            inputs
                .get(&name.to_lowercase())
                .cloned()
                .unwrap_or_else(|| StaticValue::String(String::new())),
        );
    }
    if let Some(value) = static_from_json_expression(expression, inputs, environment) {
        return Some(value);
    }
    if let Some(value) = static_to_json_expression(expression, inputs, environment) {
        return Some(value);
    }
    super::resolution::condition_input_value(expression, inputs, environment).or_else(|| {
        super::condition_values::condition_value(
            expression,
            inputs,
            environment,
            super::ConditionStatus::SUCCESS,
        )
    })
}

pub(super) fn static_to_json_expression(
    expression: &str,
    inputs: &InputState,
    environment: &EnvironmentState,
) -> Option<StaticValue> {
    let call = super::super::expressions::condition_function_call(expression)?;
    (call.function == super::super::expressions::Function::ToJson && call.arguments.len() == 1)
        .then(|| {
            let literal = format!("${{{{ {} }}}}", call.arguments[0]);
            super::super::expressions::complete_literal_expression_value(&literal)
                .and_then(|value| serde_json::to_string_pretty(&value).ok())
                .map(StaticValue::String)
                .or_else(|| {
                    super::condition_values::condition_value(
                        call.arguments[0],
                        inputs,
                        environment,
                        super::ConditionStatus::SUCCESS,
                    )
                    .and_then(super::static_json::to_json_static_value)
                })
        })?
}

pub(super) fn static_from_json_expression(
    expression: &str,
    inputs: &InputState,
    environment: &EnvironmentState,
) -> Option<StaticValue> {
    let call = super::super::expressions::condition_function_call(expression)?;
    (call.function == super::super::expressions::Function::FromJson && call.arguments.len() == 1)
        .then(|| static_from_json(call.arguments[0], inputs, environment))?
}

fn static_from_json(
    argument: &str,
    inputs: &InputState,
    environment: &EnvironmentState,
) -> Option<StaticValue> {
    let value = static_expression_value(argument, inputs, environment)?;
    let encoded = match value {
        StaticValue::Unknown => return None,
        StaticValue::Sequence(_)
        | StaticValue::Mapping
        | StaticValue::MatrixMapping(_)
        | StaticValue::NonStringable => {
            return Some(StaticValue::NonStringable);
        }
        value => value.function_string()?,
    };
    Some(
        serde_json::from_str::<serde_json::Value>(&encoded)
            .ok()
            .and_then(|value| serde_yaml::to_value(value).ok())
            .map(static_yaml_value)
            .unwrap_or(StaticValue::Invalid),
    )
}

pub(super) fn static_value_string(value: Value) -> Option<String> {
    match value {
        Value::Bool(value) => Some(value.to_string()),
        Value::Number(value) => Some(value.to_string()),
        Value::String(value) => Some(value),
        Value::Null => Some(String::new()),
        Value::Sequence(_) | Value::Mapping(_) | Value::Tagged(_) => None,
    }
}

fn static_yaml_value(value: Value) -> StaticValue {
    match value {
        Value::Bool(value) => StaticValue::Bool(value),
        Value::Number(value) => StaticValue::Number(value.to_string()),
        Value::String(value) => StaticValue::String(value),
        Value::Null => StaticValue::Null,
        Value::Sequence(_) | Value::Mapping(_) | Value::Tagged(_) => StaticValue::NonStringable,
    }
}
