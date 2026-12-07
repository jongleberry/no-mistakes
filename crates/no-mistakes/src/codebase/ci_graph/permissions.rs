//! Resolve the effective permissions of a job from workflow + job specs.
//!
//! GitHub does not merge job and workflow permissions: a job-level
//! `permissions:` block fully replaces the workflow default. When neither is
//! set, GitHub applies a repository-dependent default token; we report the
//! documented restricted default and flag it as assumed.

use super::model::{Job, Workflow};
pub use no_mistakes_rules_actions::workflow_permissions::{
    effective_permissions_from_specs, PermissionSource, ResolvedPermissions,
};

/// Resolve the effective permissions for `job` within `workflow`.
pub fn effective_permissions(workflow: &Workflow, job: &Job) -> ResolvedPermissions {
    effective_permissions_from_specs(&workflow.permissions, &job.permissions)
}
