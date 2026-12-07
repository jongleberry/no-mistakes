use super::PermissionLevel;
use serde_yaml::Value;
use std::collections::BTreeMap;

pub(super) const ALL_SCOPES: &[&str] = &[
    "actions",
    "artifact-metadata",
    "attestations",
    "checks",
    "code-quality",
    "contents",
    "copilot-requests",
    "deployments",
    "discussions",
    "id-token",
    "issues",
    "models",
    "packages",
    "pages",
    "pull-requests",
    "repository-projects",
    "security-events",
    "statuses",
    "vulnerability-alerts",
];

const READ_ONLY_SCOPES: &[&str] = &["models", "vulnerability-alerts"];
const WRITE_ONLY_SCOPES: &[&str] = &["copilot-requests", "id-token"];

#[derive(Default)]
pub(super) struct Summary {
    pub(super) writes: Vec<String>,
    pub(super) grants: BTreeMap<String, PermissionLevel>,
    pub(super) unresolved: bool,
}

pub(super) fn inspect(value: &Value) -> Summary {
    let mut result = Summary::default();
    match value {
        Value::String(text) if text == "write-all" => {
            result.writes.push("write-all".into());
            for scope in ALL_SCOPES {
                let level = if READ_ONLY_SCOPES.contains(scope) {
                    PermissionLevel::Read
                } else {
                    PermissionLevel::Write
                };
                result.grants.insert((*scope).to_owned(), level);
            }
        }
        Value::String(text) if text == "read-all" => {
            for scope in ALL_SCOPES {
                if !WRITE_ONLY_SCOPES.contains(scope) {
                    result
                        .grants
                        .insert((*scope).to_owned(), PermissionLevel::Read);
                }
            }
        }
        Value::Mapping(map) => {
            for (key, value) in map {
                let Some(scope) = key.as_str() else {
                    result.unresolved = true;
                    continue;
                };
                if scope == "<<" || !valid_scope(scope) {
                    result.unresolved = true;
                    continue;
                }
                match value.as_str() {
                    Some("write") => {
                        result.writes.push(format!("{scope}: write"));
                        result
                            .grants
                            .insert(scope.to_owned(), PermissionLevel::Write);
                    }
                    Some("read") => {
                        result
                            .grants
                            .insert(scope.to_owned(), PermissionLevel::Read);
                    }
                    Some("none") => {
                        result
                            .grants
                            .insert(scope.to_owned(), PermissionLevel::None);
                    }
                    _ => result.unresolved = true,
                }
            }
        }
        _ => result.unresolved = true,
    }
    result
}

pub(super) fn valid_scope(scope: &str) -> bool {
    ALL_SCOPES.contains(&scope)
}
