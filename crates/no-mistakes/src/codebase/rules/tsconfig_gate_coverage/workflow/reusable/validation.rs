use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::model::ReusableTarget;
use crate::codebase::workflow_topology::model::WorkflowCallEdge;

mod contracts;
mod jobs;
mod matrix;
mod workflow;

pub(super) use contracts::workflow_call_shape_valid;
pub(in crate::codebase::rules::tsconfig_gate_coverage::workflow) use jobs::valid_static_container_image_reference;
pub(super) use jobs::{
    action_step_inputs_valid_for_state, call_bindings_shape_valid,
    container_configuration_valid_for_inputs, environment_configuration_valid_for_inputs,
    reusable_call_job_shape_valid, strategy_configuration_valid_for_inputs,
    strategy_context_values_for_inputs, strategy_fail_fast_enabled_for_inputs,
};
pub(crate) use jobs::{action_target_valid, steps_shape_valid};
pub(super) use matrix::{static_matrix_combinations_for_inputs, MatrixCombinations};
pub(super) use workflow::job_concurrency_valid_for_inputs;
pub(super) use workflow::{workflow_concurrency_valid_for_inputs, workflow_shape_valid};

pub(super) fn scan_job_shape_valid(job: &Value) -> bool {
    matrix::matrix_shape_valid(job)
        && steps_shape_valid(job)
        && if job.get("uses").is_some() {
            reusable_call_job_shape_valid(job)
        } else {
            jobs::step_job_shape_valid(job)
        }
}

pub(super) use crate::codebase::rules::github_actions_workflow_files::reusable_reference::{
    canonical_local_call_target, canonical_remote_call_target, valid_remote_owner,
    valid_remote_reference, valid_remote_repository,
};

pub(super) fn validated_reusable_target(edge: &WorkflowCallEdge) -> Option<ReusableTarget> {
    if edge.local {
        let path = edge.to.clone()?;
        canonical_local_call_target(&edge.target).then_some(ReusableTarget::Local(path))
    } else {
        canonical_remote_call_target(&edge.target)
            .then(|| ReusableTarget::Remote(edge.target.clone()))
    }
}

pub(super) fn valid_job_dependencies(jobs: &serde_yaml::Mapping) -> bool {
    let mut dependencies = BTreeMap::new();
    for (job_id, job) in jobs {
        let Some(job_id) = super::super::normalized_job_id(job_id) else {
            return false;
        };
        if !valid_job_id(&job_id) {
            return false;
        }
        let Some(job) = job.as_mapping() else {
            return false;
        };
        if job.get("needs").is_some_and(|needs| {
            !matches!(needs, Value::String(_))
                && !needs
                    .as_sequence()
                    .is_some_and(|items| items.iter().all(Value::is_string))
        }) {
            return false;
        }
        let needs =
            crate::codebase::workflow_topology::value_primitives::string_list(job.get("needs"))
                .into_iter()
                .map(|need| need.to_lowercase())
                .collect::<BTreeSet<_>>();
        if dependencies.insert(job_id, needs).is_some() {
            return false;
        }
    }
    if dependencies
        .values()
        .flatten()
        .any(|need| !dependencies.contains_key(need))
    {
        return false;
    }
    let mut dependents = dependencies
        .keys()
        .map(|job_id| (job_id.clone(), Vec::new()))
        .collect::<BTreeMap<_, _>>();
    let mut remaining_needs = BTreeMap::new();
    for (job_id, needs) in &dependencies {
        remaining_needs.insert(job_id.clone(), needs.len());
        for need in needs {
            dependents
                .get_mut(need)
                .expect("dependency existence was validated")
                .push(job_id.clone());
        }
    }
    let mut ready = remaining_needs
        .iter()
        .filter_map(|(job_id, count)| (*count == 0).then_some(job_id.clone()))
        .collect::<VecDeque<_>>();
    let mut visited = 0;
    while let Some(job_id) = ready.pop_front() {
        visited += 1;
        for dependent in &dependents[&job_id] {
            let count = remaining_needs
                .get_mut(dependent)
                .expect("dependent was collected from the same job graph");
            *count -= 1;
            if *count == 0 {
                ready.push_back(dependent.clone());
            }
        }
    }
    visited == dependencies.len()
}

fn valid_job_id(job_id: &str) -> bool {
    let mut characters = job_id.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
