use super::StaticValue;
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::workflow) type StepResultPair = (&'static str, &'static str);
pub(in crate::workflow) type OutcomeWorld = BTreeMap<String, StepResultPair>;

/// Connected component of uncertain step IDs and their feasible result worlds.
/// `worlds` is `None` once the component exceeds the combination cap.
#[derive(Clone)]
pub(in crate::workflow) struct UncertainGroup {
    pub(in crate::workflow) ids: BTreeSet<String>,
    pub(in crate::workflow) worlds: Option<Vec<OutcomeWorld>>,
}

/// Results GitHub exposes for completed steps. A tolerated failure has
/// `outcome: failure` but `conclusion: success`, so retain both independently.
#[derive(Clone, Default)]
pub(in crate::workflow) struct StepOutcomes {
    outcomes: BTreeMap<String, StaticValue>,
    conclusions: BTreeMap<String, StaticValue>,
    groups: Vec<UncertainGroup>,
}

impl StepOutcomes {
    pub(in crate::workflow) fn record(&mut self, step: &Value, result: StaticValue) {
        self.record_with_conclusion(step, result.clone(), result);
    }

    pub(in crate::workflow) fn record_with_conclusion(
        &mut self,
        step: &Value,
        outcome: StaticValue,
        conclusion: StaticValue,
    ) {
        let Some(id) = step.get("id").and_then(Value::as_str) else {
            return;
        };
        let id = id.to_lowercase();
        self.outcomes.insert(id.clone(), outcome);
        self.conclusions.insert(id, conclusion);
    }

    pub(in crate::workflow) fn replace_groups_with(
        &mut self,
        group_indices: &[usize],
        step: &Value,
        conclusion: StaticValue,
        merged: UncertainGroup,
    ) {
        let Some(id) = step.get("id").and_then(Value::as_str) else {
            return;
        };
        let id = id.to_lowercase();
        self.outcomes.insert(id.clone(), StaticValue::Unknown);
        self.conclusions.insert(id, conclusion);
        let mut index = 0;
        self.groups.retain(|_| {
            let keep = !group_indices.contains(&index);
            index += 1;
            keep
        });
        self.groups.push(merged);
    }

    pub(in crate::workflow) fn has_known_outcome(&self, step: &Value) -> bool {
        let Some(id) = step.get("id").and_then(Value::as_str) else {
            return false;
        };
        self.outcomes
            .get(&id.to_lowercase())
            .is_some_and(|value| !matches!(value, StaticValue::Unknown))
    }

    pub(in crate::workflow) fn uncertain_groups(&self) -> &[UncertainGroup] {
        &self.groups
    }

    pub(in crate::workflow) fn with_world(&self, world: &OutcomeWorld) -> Self {
        let mut next = self.clone();
        for (id, &(outcome, conclusion)) in world {
            next.outcomes
                .insert(id.clone(), StaticValue::String(outcome.to_string()));
            next.conclusions
                .insert(id.clone(), StaticValue::String(conclusion.to_string()));
        }
        next
    }

    pub(in crate::workflow) fn value(&self, id: &str) -> StaticValue {
        self.outcomes
            .get(&id.to_lowercase())
            .cloned()
            .unwrap_or(StaticValue::Unknown)
    }

    pub(in crate::workflow) fn conclusion(&self, id: &str) -> StaticValue {
        self.conclusions
            .get(&id.to_lowercase())
            .cloned()
            .unwrap_or(StaticValue::Unknown)
    }
}

#[cfg(test)]
mod tests;
