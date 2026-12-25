use super::super::super::conditions::{
    step_condition_with_status, EnvironmentState, InputState, StaticBool, StaticValue, StepOutcomes,
};
use serde_yaml::Value;

const MAX_COMBINATIONS: usize = 32;

const TOLERATED_CERTAIN: &[(&str, &str)] = &[("success", "success"), ("failure", "success")];
const TOLERATED_CONDITIONAL: &[(&str, &str)] = &[
    ("skipped", "skipped"),
    ("success", "success"),
    ("failure", "success"),
];
const CONDITIONAL_NON_TOLERATED: &[(&str, &str)] =
    &[("skipped", "skipped"), ("success", "success")];

pub(super) enum StepConditionOutcome {
    Resolved(StaticBool),
    DynamicUnknown,
    UncertainFromStep,
}

pub(super) fn resolve_step_condition(
    step: &Value,
    inputs: &InputState,
    job_environment: &EnvironmentState,
    step_outcomes: &StepOutcomes,
    success: StaticBool,
) -> (EnvironmentState, StepConditionOutcome) {
    let step_env = job_environment
        .with_step_outcomes(step_outcomes)
        .with_step(step, inputs);
    let condition = step_condition_with_status(step, inputs, &step_env, success);
    if condition != StaticBool::Unknown {
        return (step_env, StepConditionOutcome::Resolved(condition));
    }
    let referenced = referenced_uncertain_ids(step, step_outcomes);
    if referenced.is_empty() {
        return (step_env, StepConditionOutcome::DynamicUnknown);
    }
    let total = referenced.iter().try_fold(1usize, |acc, (_, candidates)| {
        acc.checked_mul(candidates.len())
            .filter(|count| *count <= MAX_COMBINATIONS)
    });
    if total.is_none() {
        return (step_env, StepConditionOutcome::UncertainFromStep);
    }
    let mut results = Vec::new();
    evaluate_combinations(
        step,
        inputs,
        job_environment,
        step_outcomes,
        success,
        &referenced,
        &mut results,
    );
    (step_env, classify_results(&results))
}

pub(super) fn record_tolerated_step(
    outcomes: &mut StepOutcomes,
    step: &Value,
    condition: StaticBool,
) {
    if condition == StaticBool::True {
        outcomes.record_uncertain(
            step,
            StaticValue::String("success".to_string()),
            TOLERATED_CERTAIN,
        );
    } else {
        outcomes.record_uncertain(step, StaticValue::Unknown, TOLERATED_CONDITIONAL);
    }
}

pub(super) fn record_uncertain_conditional_step(outcomes: &mut StepOutcomes, step: &Value) {
    outcomes.record_uncertain(step, StaticValue::Unknown, CONDITIONAL_NON_TOLERATED);
}

fn referenced_uncertain_ids<'a>(
    step: &Value,
    step_outcomes: &'a StepOutcomes,
) -> Vec<(&'a str, &'a [(&'static str, &'static str)])> {
    let haystacks = collect_haystacks(step);
    if haystacks.is_empty() {
        return Vec::new();
    }
    step_outcomes
        .uncertain_entries()
        .iter()
        .filter(|(id, _)| {
            haystacks
                .iter()
                .any(|text| contains_identifier_ci(text, id))
        })
        .map(|(id, candidates)| (id.as_str(), candidates.as_slice()))
        .collect()
}

fn collect_haystacks(step: &Value) -> Vec<String> {
    let mut haystacks = Vec::new();
    if let Some(condition) = step.get("if").and_then(Value::as_str) {
        haystacks.push(condition.to_ascii_lowercase());
    }
    if let Some(env) = step.get("env").and_then(Value::as_mapping) {
        for value in env.values() {
            if let Some(text) = value.as_str() {
                haystacks.push(text.to_ascii_lowercase());
            }
        }
    }
    haystacks
}

fn contains_identifier_ci(haystack_lower: &str, id_lower: &str) -> bool {
    let bytes = haystack_lower.as_bytes();
    let mut start = 0;
    while let Some(offset) = haystack_lower[start..].find(id_lower) {
        let index = start + offset;
        let end = index + id_lower.len();
        let before_ok = index == 0 || !is_ident_byte(bytes[index - 1]);
        let after_ok = end == bytes.len() || !is_ident_byte(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        start = index + 1;
    }
    false
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

fn evaluate_combinations(
    step: &Value,
    inputs: &InputState,
    job_environment: &EnvironmentState,
    outcomes: &StepOutcomes,
    success: StaticBool,
    remaining: &[(&str, &[(&'static str, &'static str)])],
    results: &mut Vec<StaticBool>,
) {
    let Some(((id, candidates), rest)) = remaining.split_first() else {
        let env = job_environment
            .with_step_outcomes(outcomes)
            .with_step(step, inputs);
        results.push(step_condition_with_status(step, inputs, &env, success));
        return;
    };
    for &(outcome, conclusion) in *candidates {
        let next = outcomes.with_resolved(id, outcome, conclusion);
        evaluate_combinations(step, inputs, job_environment, &next, success, rest, results);
    }
}

fn classify_results(results: &[StaticBool]) -> StepConditionOutcome {
    if results.iter().all(|value| *value == StaticBool::True) {
        StepConditionOutcome::Resolved(StaticBool::True)
    } else if results.iter().all(|value| *value == StaticBool::False) {
        StepConditionOutcome::Resolved(StaticBool::False)
    } else if results.iter().all(|value| *value == StaticBool::Invalid) {
        StepConditionOutcome::Resolved(StaticBool::Invalid)
    } else if results
        .iter()
        .any(|value| matches!(value, StaticBool::False | StaticBool::Invalid))
    {
        StepConditionOutcome::UncertainFromStep
    } else {
        StepConditionOutcome::DynamicUnknown
    }
}
