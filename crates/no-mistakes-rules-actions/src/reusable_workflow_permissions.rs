//! `github-actions-reusable-workflow-permissions` workflow permission evaluation.

use crate::download_integrity::gha_kind;
use crate::job_lines::Locations;
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde::Deserialize;
use serde_yaml::Value;
use std::collections::BTreeMap;

mod document;
mod grants;
mod report;

pub use document::{first_duplicate_mapping_key_line, CalleeError, LoadedWorkflow};
use report::record_outcome;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_REUSABLE_WORKFLOW_PERMISSIONS as RULE_ID;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {}

pub fn scan_caller_workflow<L, C>(
    rel: &str,
    caller: &LoadedWorkflow,
    policy: Unanalyzable,
    load_locations: L,
    mut load_callee: C,
) -> AnalysisDiagnostics
where
    L: FnOnce() -> Locations,
    C: FnMut(&str) -> Result<LoadedWorkflow, CalleeError>,
{
    match caller {
        LoadedWorkflow::Value(caller) => {
            scan_value_caller(rel, caller, policy, load_locations, &mut load_callee)
        }
        LoadedWorkflow::Document(caller) => {
            scan_document_caller(rel, caller, policy, &mut load_callee)
        }
        LoadedWorkflow::Empty => AnalysisDiagnostics::default(),
    }
}

fn scan_value_caller<L, C>(
    rel: &str,
    caller: &Value,
    policy: Unanalyzable,
    load_locations: L,
    load_callee: &mut C,
) -> AnalysisDiagnostics
where
    L: FnOnce() -> Locations,
    C: FnMut(&str) -> Result<LoadedWorkflow, CalleeError>,
{
    let mut result = AnalysisDiagnostics::default();
    let Some(jobs) = caller.get("jobs").and_then(Value::as_mapping) else {
        return result;
    };
    let locations = load_locations();
    for (name, job) in jobs {
        let Some(name) = name.as_str() else { continue };
        let Some(target) = job
            .get("uses")
            .and_then(Value::as_str)
            .and_then(local_workflow_target)
        else {
            continue;
        };
        let line = locations.line(name);
        let outcome = compare_with(
            target,
            || grants::effective(caller, job).map_err(CalleeError::Reason),
            load_callee,
        );
        record_outcome(&mut result, policy, rel, line, name, target, outcome);
    }
    result
}

fn scan_document_caller<C>(
    rel: &str,
    doc: &Document,
    policy: Unanalyzable,
    load_callee: &mut C,
) -> AnalysisDiagnostics
where
    C: FnMut(&str) -> Result<LoadedWorkflow, CalleeError>,
{
    let mut result = AnalysisDiagnostics::default();
    let Some(&root_id) = doc.roots().first() else {
        return result;
    };
    let Some(jobs) = doc
        .last_field_pair(root_id, "jobs")
        .and_then(|(_, jobs_id)| doc.mapping(jobs_id))
    else {
        return result;
    };
    let mut last_jobs = BTreeMap::new();
    for pair in jobs.as_chunks::<2>().0 {
        if let Some(name) = doc.key(pair[0]) {
            last_jobs.insert(name, (pair[0], pair[1]));
        }
    }
    for (name, (key_id, job_id)) in last_jobs {
        let Some(target) = doc
            .last_field_pair(job_id, "uses")
            .and_then(|(_, uses_id)| doc.scalar(uses_id))
            .and_then(local_workflow_target)
        else {
            continue;
        };
        let line = doc.node_line(key_id).unwrap_or(1);
        let outcome = compare_with(
            target,
            || document::effective_doc(doc, root_id, job_id).map_err(CalleeError::Reason),
            load_callee,
        );
        record_outcome(&mut result, policy, rel, line, name, target, outcome);
    }
    result
}

fn local_workflow_target(uses: &str) -> Option<&str> {
    let target = uses
        .strip_prefix("./")
        .or_else(|| uses.strip_prefix("$/"))?;
    (gha_kind(target) == Some(false)).then_some(target)
}

fn compare_with<E, C>(
    target: &str,
    effective: E,
    load_callee: &mut C,
) -> Result<Vec<String>, CalleeError>
where
    E: FnOnce() -> Result<Option<grants::Grants>, CalleeError>,
    C: FnMut(&str) -> Result<LoadedWorkflow, CalleeError>,
{
    let callee = load_callee(target)?;
    let requested = document::requests_loaded(&callee).map_err(CalleeError::Reason)?;
    if requested.is_empty() {
        return Ok(Vec::new());
    }
    let available = effective()?.ok_or(CalleeError::Reason(
        "caller permissions depend on repository or event defaults",
    ))?;
    Ok(grants::missing_scopes(&available, requested))
}

#[cfg(test)]
mod tests;
