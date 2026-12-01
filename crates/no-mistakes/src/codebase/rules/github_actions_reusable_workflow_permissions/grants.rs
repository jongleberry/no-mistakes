use crate::codebase::ci_graph::{
    model::{PermissionLevel, PermissionSpec, PERMISSION_SCOPES},
    parse::parse_permission_spec,
    permissions::effective_permissions_from_specs,
};
use serde_yaml::Value;
use std::collections::BTreeMap;

pub(super) type Grants = BTreeMap<String, PermissionLevel>;

pub(super) fn effective(workflow: &Value, job: &Value) -> Result<Option<Grants>, &'static str> {
    if job.get("permissions").is_none() && job.get("<<").is_some() {
        return Err("job merge may supply permissions");
    }
    let spec = match job.get("permissions") {
        Some(spec) => Some(spec),
        None => {
            if workflow.get("permissions").is_none() && workflow.get("<<").is_some() {
                return Err("workflow merge may supply permissions");
            }
            workflow.get("permissions")
        }
    };
    grant(spec)
}

pub(super) fn requests(callee: &Value) -> Result<Grants, &'static str> {
    if !callee.get("on").is_some_and(|on| match on {
        Value::Mapping(events) => events.contains_key("workflow_call"),
        Value::Sequence(events) => events
            .iter()
            .any(|event| event.as_str() == Some("workflow_call")),
        _ => on.as_str() == Some("workflow_call"),
    }) {
        return Err("called workflow does not declare workflow_call");
    }
    let jobs = callee
        .get("jobs")
        .and_then(Value::as_mapping)
        .ok_or("called workflow jobs are not a mapping")?;
    if jobs.contains_key("<<") {
        return Err("called workflow merge may supply jobs");
    }
    let mut result = Grants::new();
    for job in jobs.values() {
        if !job.is_mapping() {
            return Err("called workflow job is not a mapping");
        }
        for (scope, level) in effective(callee, job)?.into_iter().flatten() {
            if scope == "metadata" || level == PermissionLevel::None {
                continue;
            }
            let current = result.entry(scope).or_insert(level);
            if level == PermissionLevel::Write {
                *current = level;
            }
        }
    }
    Ok(result)
}

fn grant(spec: Option<&Value>) -> Result<Option<Grants>, &'static str> {
    let Some(value) = spec else { return Ok(None) };
    let valid = match value {
        Value::String(text) => matches!(text.as_str(), "read-all" | "write-all"),
        Value::Mapping(map) => map.iter().all(|(key, level)| {
            let Some(scope) = key.as_str() else {
                return false;
            };
            PERMISSION_SCOPES.contains(&scope)
                && matches!(level.as_str(), Some("none" | "read" | "write"))
        }),
        _ => false,
    };
    if !valid {
        return Err("permissions are not fully static");
    }
    let parsed = parse_permission_spec(Some(value));
    Ok(Some(
        effective_permissions_from_specs(&PermissionSpec::Unspecified, &parsed).scopes,
    ))
}

pub(super) fn missing_scopes(available: &Grants, requested: Grants) -> Vec<String> {
    requested
        .into_iter()
        .filter_map(|(scope, level)| {
            let granted = available.get(&scope);
            let missing = match level {
                PermissionLevel::Write => granted != Some(&PermissionLevel::Write),
                PermissionLevel::Read => !matches!(
                    granted,
                    Some(PermissionLevel::Read | PermissionLevel::Write)
                ),
                PermissionLevel::None => false,
            };
            missing.then(|| {
                let level = if level == PermissionLevel::Write {
                    "write"
                } else {
                    "read"
                };
                format!("{scope}: {level}")
            })
        })
        .collect()
}
