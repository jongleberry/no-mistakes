use super::super::super::conditions::{
    step_condition_with_status, EnvironmentState, InputState, OutcomeWorld, StaticBool,
    StaticValue, StepOutcomes, UncertainGroup,
};
use serde_yaml::Value;
use std::collections::BTreeSet;

mod worlds;
use worlds::{build_merged_worlds, combine_group_worlds, referenced_group_indices};

pub(super) enum StepConditionOutcome {
    Resolved(StaticBool),
    DynamicUnknown,
    UncertainFromStep,
}

pub(super) struct StepConditionResolution {
    pub(super) environment: EnvironmentState,
    pub(super) outcome: StepConditionOutcome,
    group_indices: Vec<usize>,
    per_world: Option<Vec<(OutcomeWorld, StaticBool)>>,
}

pub(super) fn resolve_step_condition(
    step: &Value,
    inputs: &InputState,
    job_environment: &EnvironmentState,
    step_outcomes: &StepOutcomes,
    success: StaticBool,
) -> StepConditionResolution {
    let environment = job_environment
        .with_step_outcomes(step_outcomes)
        .with_step(step, inputs);
    let condition = step_condition_with_status(step, inputs, &environment, success);
    if condition != StaticBool::Unknown {
        return unresolved(
            environment,
            StepConditionOutcome::Resolved(condition),
            Vec::new(),
        );
    }
    let group_indices = referenced_group_indices(step, step_outcomes);
    if group_indices.is_empty() {
        return unresolved(
            environment,
            StepConditionOutcome::DynamicUnknown,
            Vec::new(),
        );
    }
    let Some(combined) = combine_group_worlds(step_outcomes.uncertain_groups(), &group_indices)
    else {
        return unresolved(
            environment,
            StepConditionOutcome::UncertainFromStep,
            group_indices,
        );
    };
    let per_world: Vec<(OutcomeWorld, StaticBool)> = combined
        .into_iter()
        .map(|world| {
            let scoped = step_outcomes.with_world(&world);
            let env = job_environment
                .with_step_outcomes(&scoped)
                .with_step(step, inputs);
            let result = step_condition_with_status(step, inputs, &env, success);
            (world, result)
        })
        .collect();
    let outcome = classify_results(&per_world);
    StepConditionResolution {
        environment,
        outcome,
        group_indices,
        per_world: Some(per_world),
    }
}

pub(super) fn record_step_uncertainty(
    outcomes: &mut StepOutcomes,
    step: &Value,
    resolution: &StepConditionResolution,
    condition: StaticBool,
    continue_on_error: bool,
) {
    let Some(raw_id) = step.get("id").and_then(Value::as_str) else {
        return;
    };
    let id = raw_id.to_lowercase();
    let conclusion = if continue_on_error && condition == StaticBool::True {
        StaticValue::String("success".to_string())
    } else {
        StaticValue::Unknown
    };
    let mut ids = BTreeSet::from([id.clone()]);
    for &index in &resolution.group_indices {
        ids.extend(outcomes.uncertain_groups()[index].ids.iter().cloned());
    }
    let worlds = build_merged_worlds(&id, resolution, condition, continue_on_error);
    outcomes.replace_groups_with(
        &resolution.group_indices,
        step,
        conclusion,
        UncertainGroup { ids, worlds },
    );
}

fn unresolved(
    environment: EnvironmentState,
    outcome: StepConditionOutcome,
    group_indices: Vec<usize>,
) -> StepConditionResolution {
    StepConditionResolution {
        environment,
        outcome,
        group_indices,
        per_world: None,
    }
}

fn classify_results(per_world: &[(OutcomeWorld, StaticBool)]) -> StepConditionOutcome {
    if per_world.iter().all(|(_, v)| *v == StaticBool::True) {
        StepConditionOutcome::Resolved(StaticBool::True)
    } else if per_world.iter().all(|(_, v)| *v == StaticBool::False) {
        StepConditionOutcome::Resolved(StaticBool::False)
    } else if per_world.iter().all(|(_, v)| *v == StaticBool::Invalid) {
        StepConditionOutcome::Resolved(StaticBool::Invalid)
    } else if per_world
        .iter()
        .any(|(_, v)| matches!(v, StaticBool::False | StaticBool::Invalid))
    {
        StepConditionOutcome::UncertainFromStep
    } else {
        StepConditionOutcome::DynamicUnknown
    }
}
