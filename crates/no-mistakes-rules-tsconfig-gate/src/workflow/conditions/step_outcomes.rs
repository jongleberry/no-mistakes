use super::StaticValue;
use serde_yaml::Value;
use std::collections::BTreeMap;

/// Results GitHub exposes for completed steps. A tolerated failure has
/// `outcome: failure` but `conclusion: success`, so retain both independently.
#[derive(Clone, Default)]
pub(in crate::workflow) struct StepOutcomes {
    outcomes: BTreeMap<String, StaticValue>,
    conclusions: BTreeMap<String, StaticValue>,
    uncertain: BTreeMap<String, Vec<(&'static str, &'static str)>>,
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
        self.conclusions.insert(id.clone(), conclusion);
        self.uncertain.remove(&id);
    }

    pub(in crate::workflow) fn record_uncertain(
        &mut self,
        step: &Value,
        conclusion: StaticValue,
        candidates: &[(&'static str, &'static str)],
    ) {
        let Some(id) = step.get("id").and_then(Value::as_str) else {
            return;
        };
        let id = id.to_lowercase();
        self.outcomes.insert(id.clone(), StaticValue::Unknown);
        self.conclusions.insert(id.clone(), conclusion);
        self.uncertain.insert(id, candidates.to_vec());
    }

    pub(in crate::workflow) fn has_known_outcome(&self, step: &Value) -> bool {
        let Some(id) = step.get("id").and_then(Value::as_str) else {
            return false;
        };
        self.outcomes
            .get(&id.to_lowercase())
            .is_some_and(|value| !matches!(value, StaticValue::Unknown))
    }

    pub(in crate::workflow) fn uncertain_entries(
        &self,
    ) -> &BTreeMap<String, Vec<(&'static str, &'static str)>> {
        &self.uncertain
    }

    pub(in crate::workflow) fn with_resolved(
        &self,
        id: &str,
        outcome: &str,
        conclusion: &str,
    ) -> Self {
        let mut next = self.clone();
        let id = id.to_lowercase();
        next.outcomes
            .insert(id.clone(), StaticValue::String(outcome.to_string()));
        next.conclusions
            .insert(id.clone(), StaticValue::String(conclusion.to_string()));
        next.uncertain.remove(&id);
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
