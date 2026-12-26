use super::super::super::conditions::{InputState, StaticBool, StaticValue, StepOutcomes};
use super::super::validation::action_step_inputs_valid_for_state;
use super::super::ScanContext;
use super::{
    checkout::CheckoutState,
    local_action,
    outcome_condition::{record_step_uncertainty, StepConditionResolution},
};
use serde_yaml::Value;

pub(super) struct ActionStepConfiguration<'a, 'context> {
    pub(super) inputs: &'a InputState,
    pub(super) resolution: &'a StepConditionResolution,
    pub(super) context: &'a ScanContext<'context>,
    pub(super) condition: StaticBool,
    pub(super) condition_uncertain_from_step: bool,
    pub(super) continue_on_error: bool,
}

pub(super) struct ActionStepState<'a> {
    pub(super) step_outcomes: &'a mut StepOutcomes,
    pub(super) checkout: &'a mut CheckoutState,
    pub(super) failed: &'a mut bool,
    pub(super) indeterminate: &'a mut bool,
}

pub(super) fn action_step_stops_job(
    step: &Value,
    configuration: &ActionStepConfiguration<'_, '_>,
    state: &mut ActionStepState<'_>,
) -> bool {
    if !action_step_inputs_valid_for_state(
        step,
        configuration.inputs,
        &configuration.resolution.environment,
    ) {
        if configuration.continue_on_error {
            return false;
        }
        if configuration.condition == StaticBool::True {
            state
                .step_outcomes
                .record(step, StaticValue::String("failure".to_string()));
        }
        *state.failed |= configuration.condition == StaticBool::True;
        return true;
    }
    state.checkout.observe(
        step,
        configuration.condition,
        configuration.inputs,
        &configuration.resolution.environment,
    );
    if configuration.continue_on_error {
        record_step_uncertainty(
            state.step_outcomes,
            step,
            configuration.resolution,
            configuration.condition,
            true,
        );
        return false;
    }
    if configuration.condition == StaticBool::True {
        state
            .step_outcomes
            .record(step, StaticValue::String("success".to_string()));
    } else if configuration.condition_uncertain_from_step {
        record_step_uncertainty(
            state.step_outcomes,
            step,
            configuration.resolution,
            configuration.condition,
            false,
        );
    }
    if let Some(available) = local_action::available(
        step,
        state.checkout,
        configuration.context.local_actions,
        configuration
            .resolution
            .environment
            .runner_os()
            .function_string()
            .as_deref(),
    ) {
        if !available {
            if configuration.condition == StaticBool::True {
                state
                    .step_outcomes
                    .record(step, StaticValue::String("failure".to_string()));
                *state.failed = true;
            } else {
                *state.indeterminate = true;
            }
            return true;
        }
    }
    false
}
