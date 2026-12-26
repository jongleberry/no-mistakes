use super::super::super::super::conditions::{
    OutcomeWorld, StaticBool, StepOutcomes, StepResultPair, UncertainGroup,
};
use super::StepConditionResolution;
use serde_yaml::Value;

pub(super) const MAX_COMBINATIONS: usize = 32;
const SKIPPED: &[StepResultPair] = &[("skipped", "skipped")];
const SUCCEEDED: &[StepResultPair] = &[("success", "success")];
const TOLERATED_CERTAIN: &[StepResultPair] = &[("success", "success"), ("failure", "success")];
const TOLERATED_CONDITIONAL: &[StepResultPair] = &[
    ("skipped", "skipped"),
    ("success", "success"),
    ("failure", "success"),
];
const CONDITIONAL_NON_TOLERATED: &[StepResultPair] =
    &[("skipped", "skipped"), ("success", "success")];

pub(super) fn build_merged_worlds(
    id: &str,
    resolution: &StepConditionResolution,
    condition: StaticBool,
    continue_on_error: bool,
) -> Option<Vec<OutcomeWorld>> {
    if resolution.group_indices.is_empty() {
        let pairs = if condition == StaticBool::True {
            TOLERATED_CERTAIN
        } else {
            TOLERATED_CONDITIONAL
        };
        return Some(
            pairs
                .iter()
                .map(|&pair| OutcomeWorld::from([(id.to_string(), pair)]))
                .collect(),
        );
    }
    let per_world = resolution.per_world.as_ref()?;
    let mut merged = Vec::new();
    for (world, world_cond) in per_world {
        let pairs = match (world_cond, continue_on_error) {
            (StaticBool::False, _) => SKIPPED,
            (StaticBool::True, true) => TOLERATED_CERTAIN,
            (StaticBool::True, false) => SUCCEEDED,
            (_, true) => TOLERATED_CONDITIONAL,
            (_, false) => CONDITIONAL_NON_TOLERATED,
        };
        if merged.len() + pairs.len() > MAX_COMBINATIONS {
            return None;
        }
        for &pair in pairs {
            let mut next = world.clone();
            next.insert(id.to_string(), pair);
            merged.push(next);
        }
    }
    Some(merged)
}

pub(super) fn combine_group_worlds(
    groups: &[UncertainGroup],
    indices: &[usize],
) -> Option<Vec<OutcomeWorld>> {
    let mut combined = vec![OutcomeWorld::new()];
    for &index in indices {
        let worlds = groups[index].worlds.as_ref()?;
        let count = combined.len().checked_mul(worlds.len())?;
        if count > MAX_COMBINATIONS {
            return None;
        }
        let mut next = Vec::with_capacity(count);
        for left in &combined {
            for right in worlds {
                let mut merged = left.clone();
                merged.extend(right.iter().map(|(k, &v)| (k.clone(), v)));
                next.push(merged);
            }
        }
        combined = next;
    }
    Some(combined)
}

pub(super) fn referenced_group_indices(step: &Value, step_outcomes: &StepOutcomes) -> Vec<usize> {
    let mut haystacks = Vec::new();
    if let Some(cond) = step.get("if").and_then(Value::as_str) {
        haystacks.push(cond.to_ascii_lowercase());
    }
    if let Some(env) = step.get("env").and_then(Value::as_mapping) {
        haystacks.extend(
            env.values()
                .filter_map(Value::as_str)
                .map(str::to_ascii_lowercase),
        );
    }
    if haystacks.is_empty() {
        return Vec::new();
    }
    step_outcomes
        .uncertain_groups()
        .iter()
        .enumerate()
        .filter(|(_, group)| {
            group.ids.iter().any(|id| {
                haystacks
                    .iter()
                    .any(|text| contains_identifier_ci(text, id))
            })
        })
        .map(|(index, _)| index)
        .collect()
}

fn contains_identifier_ci(haystack_lower: &str, id_lower: &str) -> bool {
    let bytes = haystack_lower.as_bytes();
    let mut start = 0;
    while let Some(offset) = haystack_lower[start..].find(id_lower) {
        let (index, end) = (start + offset, start + offset + id_lower.len());
        let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
        if (index == 0 || !is_ident(bytes[index - 1]))
            && (end == bytes.len() || !is_ident(bytes[end]))
        {
            return true;
        }
        start = index + 1;
    }
    false
}
