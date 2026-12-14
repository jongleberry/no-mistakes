use super::{SecretAvailability, SecretState, StaticValue, StepOutcomes};
use serde_yaml::Value;
use std::collections::BTreeMap;

mod values;
use values::values;

#[derive(Clone)]
pub(crate) struct EnvironmentState {
    values: BTreeMap<String, StaticValue>,
    secrets: SecretState,
    step_outcomes: StepOutcomes,
    runner_os: StaticValue,
}

impl Default for EnvironmentState {
    fn default() -> Self {
        Self {
            values: BTreeMap::new(),
            secrets: SecretState::direct(),
            step_outcomes: StepOutcomes::default(),
            runner_os: StaticValue::Unknown,
        }
    }
}

impl EnvironmentState {
    pub(crate) fn from_workflow(
        workflow: &Value,
        secrets: &SecretState,
        inputs: &super::InputState,
    ) -> Self {
        Self {
            values: values(
                workflow.get("env"),
                secrets,
                inputs,
                &EnvironmentState::default(),
            ),
            secrets: secrets.clone(),
            step_outcomes: StepOutcomes::default(),
            runner_os: StaticValue::Unknown,
        }
    }

    pub(crate) fn with_job(&self, job: &Value, inputs: &super::InputState) -> Self {
        self.with_scope(job, inputs)
    }

    pub(crate) fn with_step(&self, step: &Value, inputs: &super::InputState) -> Self {
        self.with_scope(step, inputs)
    }

    pub(crate) fn value(&self, name: &str) -> Option<StaticValue> {
        self.values.get(&name.to_lowercase()).cloned()
    }

    pub(crate) fn step_outcome(&self, id: &str) -> StaticValue {
        self.step_outcomes.value(id)
    }

    pub(crate) fn step_conclusion(&self, id: &str) -> StaticValue {
        self.step_outcomes.conclusion(id)
    }

    pub(crate) fn runner_os(&self) -> StaticValue {
        self.runner_os.clone()
    }

    pub(crate) fn has_invalid_value(&self) -> bool {
        self.values.values().any(|value| {
            matches!(
                value,
                StaticValue::Sequence(_)
                    | StaticValue::Mapping
                    | StaticValue::MatrixMapping(_)
                    | StaticValue::NonStringable
                    | StaticValue::Invalid
            )
        })
    }

    pub(crate) fn with_runner_os(&self, runner_os: Option<&str>) -> Self {
        Self {
            values: self.values.clone(),
            secrets: self.secrets.clone(),
            step_outcomes: self.step_outcomes.clone(),
            runner_os: runner_os
                .map(|runner_os| StaticValue::String(runner_os.to_string()))
                .unwrap_or(StaticValue::Unknown),
        }
    }

    pub(crate) fn with_step_outcomes(&self, step_outcomes: &StepOutcomes) -> Self {
        Self {
            values: self.values.clone(),
            secrets: self.secrets.clone(),
            step_outcomes: step_outcomes.clone(),
            runner_os: self.runner_os.clone(),
        }
    }

    pub(crate) fn secret_availability(&self, name: &str) -> SecretAvailability {
        self.secrets.availability(name)
    }

    pub(crate) fn secret_value(&self, name: &str) -> Option<StaticValue> {
        self.secrets.value(name)
    }

    fn with_scope(&self, scope: &Value, inputs: &super::InputState) -> Self {
        let mut environment_values = self.values.clone();
        environment_values.extend(values(scope.get("env"), &self.secrets, inputs, self));
        Self {
            values: environment_values,
            secrets: self.secrets.clone(),
            step_outcomes: self.step_outcomes.clone(),
            runner_os: self.runner_os.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
