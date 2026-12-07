use super::ceiling::{effective_ceiling, exceeded_scopes};
use super::findings::{exceeds_ceiling, inherited, unresolved};
use super::{permissions, Options};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::Value;

pub(super) struct JobCtx<'a> {
    pub(super) rel: &'a str,
    pub(super) has_root_permission: bool,
    pub(super) has_root_merge: bool,
    pub(super) summary: &'a permissions::Summary,
    pub(super) locations: &'a crate::job_lines::Locations,
    pub(super) policy: Unanalyzable,
    pub(super) options: &'a Options,
}

pub(super) fn check_job(
    ctx: &JobCtx<'_>,
    job_id: &str,
    job_value: &Value,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let rel = ctx.rel;
    let line = ctx.locations.line(job_id);
    let Some(job) = job_value.as_mapping() else {
        diagnostics.unanalyzable(
            ctx.policy,
            unresolved(rel, line, job_id, "job definition is not a mapping"),
        );
        return;
    };
    let ceiling = effective_ceiling(ctx.options, rel, job_id);
    if let Some(own) = job.get(Value::String("permissions".to_owned())) {
        let own_summary = permissions::inspect(own);
        let perm_line = ctx.locations.job_permissions_line(job_id);
        if own_summary.unresolved {
            diagnostics.unanalyzable(
                ctx.policy,
                unresolved(
                    rel,
                    perm_line,
                    job_id,
                    "job permissions are not fully static",
                ),
            );
        }
        if let Some(ceil) = &ceiling {
            let violations = exceeded_scopes(&own_summary.grants, ceil);
            if !violations.is_empty() {
                diagnostics.findings.push(exceeds_ceiling(
                    rel,
                    perm_line,
                    job_id,
                    false,
                    &violations,
                ));
            }
        }
        return;
    }
    if job.contains_key(Value::String("<<".to_owned())) {
        diagnostics.unanalyzable(
            ctx.policy,
            unresolved(rel, line, job_id, "job merge may supply permissions"),
        );
        return;
    }
    if !ctx.summary.writes.is_empty() {
        diagnostics
            .findings
            .push(inherited(rel, line, job_id, &ctx.summary.writes));
    }
    if let Some(ceil) = &ceiling {
        if !ctx.has_root_permission && !ctx.has_root_merge {
            diagnostics.unanalyzable(
                ctx.policy,
                unresolved(
                    rel,
                    line,
                    job_id,
                    "job has no explicit workflow or job permissions to verify against ceiling",
                ),
            );
        } else if ctx.has_root_permission {
            let violations = exceeded_scopes(&ctx.summary.grants, ceil);
            if !violations.is_empty() {
                diagnostics
                    .findings
                    .push(exceeds_ceiling(rel, line, job_id, true, &violations));
            }
        }
    }
}
