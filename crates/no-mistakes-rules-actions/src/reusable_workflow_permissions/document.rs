use super::grants::{self, Grants};
use crate::workflow_permissions::{
    effective_permissions_from_specs, PermissionLevel, PermissionSpec, PERMISSION_SCOPES,
};
use crate::yaml_document::{Document, Kind};
use rustc_hash::FxHashSet;
use serde_yaml::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone)]
pub enum LoadedWorkflow {
    Value(Arc<Value>),
    Document(Arc<Document>),
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalleeError {
    OutsideCheckout,
    Reason(&'static str),
}

#[derive(Eq, Hash, PartialEq)]
enum KeyIdentity<'a> {
    String(&'a str),
    Primitive(&'a str),
    Null,
    Node(usize),
}

/// Match `serde_yaml::Value`'s duplicate-key rejection across mappings in `doc`.
pub fn first_duplicate_mapping_key_line(doc: &Document) -> Option<usize> {
    for node in &doc.nodes {
        let Kind::Mapping(children) = &node.kind else {
            continue;
        };
        let mut seen = FxHashSet::default();
        for pair in children.as_chunks::<2>().0 {
            let resolved = doc.resolved(pair[0]);
            let identity = match &resolved.kind {
                Kind::String(text) => KeyIdentity::String(text.as_str()),
                Kind::Other => match resolved.primitive.as_deref() {
                    Some(primitive) => KeyIdentity::Primitive(primitive),
                    None => KeyIdentity::Null,
                },
                _ => KeyIdentity::Node(doc.resolved_id(pair[0])),
            };
            if !seen.insert(identity) {
                return Some(node.line);
            }
        }
    }
    None
}

pub(super) fn requests_loaded(callee: &LoadedWorkflow) -> Result<Grants, &'static str> {
    match callee {
        LoadedWorkflow::Value(value) => grants::requests(value),
        LoadedWorkflow::Document(doc) => requests_doc(doc),
        LoadedWorkflow::Empty => Err("called workflow does not declare workflow_call"),
    }
}

pub(super) fn effective_doc(
    doc: &Document,
    workflow_id: usize,
    job_id: usize,
) -> Result<Option<Grants>, &'static str> {
    let job_perms = doc
        .last_field_pair(job_id, "permissions")
        .map(|(_, value)| value);
    if job_perms.is_none() && doc.field(job_id, "<<").is_some() {
        return Err("job merge may supply permissions");
    }
    let spec = match job_perms {
        Some(spec) => Some(spec),
        None => {
            let wf_perms = doc
                .last_field_pair(workflow_id, "permissions")
                .map(|(_, value)| value);
            if wf_perms.is_none() && doc.field(workflow_id, "<<").is_some() {
                return Err("workflow merge may supply permissions");
            }
            wf_perms
        }
    };
    grant_doc(doc, spec)
}

pub(super) fn requests_doc(doc: &Document) -> Result<Grants, &'static str> {
    let Some(&root_id) = doc.roots().first() else {
        return Err("called workflow does not declare workflow_call");
    };
    let has_workflow_call = doc
        .last_field_pair(root_id, "on")
        .map(|(_, on_id)| on_id)
        .is_some_and(|on_id| {
            if let Some(events) = doc.mapping(on_id) {
                events
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .any(|pair| doc.key(pair[0]) == Some("workflow_call"))
            } else if let Some(events) = doc.sequence(on_id) {
                events
                    .iter()
                    .any(|&event| doc.scalar(event) == Some("workflow_call"))
            } else {
                doc.scalar(on_id) == Some("workflow_call")
            }
        });
    if !has_workflow_call {
        return Err("called workflow does not declare workflow_call");
    }
    let jobs = doc
        .last_field_pair(root_id, "jobs")
        .and_then(|(_, jobs_id)| doc.mapping(jobs_id))
        .ok_or("called workflow jobs are not a mapping")?;
    if jobs
        .as_chunks::<2>()
        .0
        .iter()
        .any(|pair| doc.key(pair[0]) == Some("<<"))
    {
        return Err("called workflow merge may supply jobs");
    }
    let mut result = Grants::new();
    for pair in jobs.as_chunks::<2>().0 {
        let job_id = pair[1];
        if doc.mapping(job_id).is_none() {
            return Err("called workflow job is not a mapping");
        }
        for (scope, level) in effective_doc(doc, root_id, job_id)?.into_iter().flatten() {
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

fn grant_doc(doc: &Document, spec: Option<usize>) -> Result<Option<Grants>, &'static str> {
    let Some(id) = spec else { return Ok(None) };
    let parsed = match &doc.resolved(id).kind {
        Kind::String(text) => match text.as_str() {
            "read-all" => PermissionSpec::ReadAll,
            "write-all" => PermissionSpec::WriteAll,
            _ => return Err("permissions are not fully static"),
        },
        Kind::Mapping(pairs) => {
            let mut scopes = BTreeMap::new();
            for pair in pairs.as_chunks::<2>().0 {
                let Some(scope) = doc.key(pair[0]) else {
                    return Err("permissions are not fully static");
                };
                if !PERMISSION_SCOPES.contains(&scope) {
                    return Err("permissions are not fully static");
                }
                let level = match doc.scalar(pair[1]) {
                    Some("none") => PermissionLevel::None,
                    Some("read") => PermissionLevel::Read,
                    Some("write") => PermissionLevel::Write,
                    _ => return Err("permissions are not fully static"),
                };
                scopes.insert(scope.to_string(), level);
            }
            if scopes.is_empty() {
                PermissionSpec::Empty
            } else {
                PermissionSpec::Map(scopes)
            }
        }
        _ => return Err("permissions are not fully static"),
    };
    Ok(Some(
        effective_permissions_from_specs(&PermissionSpec::Unspecified, &parsed).scopes,
    ))
}
