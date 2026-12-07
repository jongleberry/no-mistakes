//! Shared GitHub Actions `permissions:` model, parser, and expansion logic.

use serde::Serialize;
use serde_yaml::Value;
use std::collections::BTreeMap;

mod expand;

/// GitHub Actions `permissions:` value.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case", tag = "kind", content = "scopes")]
pub enum PermissionSpec {
    /// `permissions:` absent at this level.
    Unspecified,
    /// `permissions: read-all`.
    ReadAll,
    /// `permissions: write-all`.
    WriteAll,
    /// `permissions: {}` — explicitly no permissions.
    Empty,
    /// Explicit `scope: level` map.
    Map(BTreeMap<String, PermissionLevel>),
}

/// Access level for a permission scope.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionLevel {
    Read,
    Write,
    None,
}

/// The GitHub Actions permission scopes accepted in a workflow `permissions:`
/// block (per the workflow-syntax docs) that `read-all`/`write-all` expand.
/// Per-scope `read`/`write` capability is applied in [`self::expand`] so
/// the shorthands never report an impossible level. This list reflects the
/// documented scopes and may need updating as GitHub adds new ones.
pub const PERMISSION_SCOPES: &[&str] = &[
    "actions",
    "artifact-metadata",
    "attestations",
    "checks",
    "code-quality",
    "contents",
    "deployments",
    "discussions",
    "id-token",
    "issues",
    "models",
    "packages",
    "pages",
    "pull-requests",
    "security-events",
    "statuses",
    "vulnerability-alerts",
];

/// Where a job's effective permissions came from.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionSource {
    /// Job-level `permissions:`.
    Job,
    /// Inherited workflow-level default.
    Workflow,
    /// GitHub's assumed default (no `permissions:` anywhere).
    Default,
}

/// The resolved permissions for a job.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ResolvedPermissions {
    /// Origin of these permissions.
    pub source: PermissionSource,
    /// Scope → access level. Empty means no permissions granted.
    pub scopes: BTreeMap<String, PermissionLevel>,
    /// True when `scopes` is GitHub's assumed default rather than configured.
    pub assumed_default: bool,
}

/// Parse a `permissions:` value (workflow- or job-level).
///
/// This is intentionally lenient: GitHub validates the workflow schema and
/// rejects invalid permission strings/levels, but `ci impact` only does
/// best-effort analysis, so an unknown shorthand string is treated as `Empty`
/// and an unknown level is dropped rather than erroring. Use `actionlint` for
/// schema validation.
pub fn parse_permission_spec(value: Option<&Value>) -> PermissionSpec {
    match value {
        None | Some(Value::Null) => PermissionSpec::Unspecified,
        Some(Value::String(s)) => match s.as_str() {
            "read-all" => PermissionSpec::ReadAll,
            "write-all" => PermissionSpec::WriteAll,
            // `permissions: {}` parses as a mapping; a bare `none`-like string is
            // treated as an unknown single value → empty.
            _ => PermissionSpec::Empty,
        },
        Some(Value::Mapping(map)) => {
            if map.is_empty() {
                return PermissionSpec::Empty;
            }
            let mut scopes = BTreeMap::new();
            for (key, val) in map {
                if let (Some(scope), Some(level)) = (key.as_str(), val.as_str()) {
                    if let Some(level) = parse_permission_level(level) {
                        scopes.insert(scope.to_string(), level);
                    }
                }
            }
            PermissionSpec::Map(scopes)
        }
        _ => PermissionSpec::Unspecified,
    }
}

fn parse_permission_level(value: &str) -> Option<PermissionLevel> {
    match value {
        "read" => Some(PermissionLevel::Read),
        "write" => Some(PermissionLevel::Write),
        "none" => Some(PermissionLevel::None),
        _ => None,
    }
}

/// Resolve effective permissions from already parsed workflow/job specs.
pub fn effective_permissions_from_specs(
    workflow: &PermissionSpec,
    job: &PermissionSpec,
) -> ResolvedPermissions {
    if !matches!(job, PermissionSpec::Unspecified) {
        return ResolvedPermissions {
            source: PermissionSource::Job,
            scopes: expand::expand(job),
            assumed_default: false,
        };
    }
    if !matches!(workflow, PermissionSpec::Unspecified) {
        return ResolvedPermissions {
            source: PermissionSource::Workflow,
            scopes: expand::expand(workflow),
            assumed_default: false,
        };
    }
    ResolvedPermissions {
        source: PermissionSource::Default,
        scopes: expand::assumed_default_scopes(),
        assumed_default: true,
    }
}

#[cfg(test)]
mod tests;
