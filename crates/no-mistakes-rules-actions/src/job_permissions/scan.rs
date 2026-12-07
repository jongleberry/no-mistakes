use super::findings::{missing_workflow, unresolved};
use super::job::{check_job, JobCtx};
use super::{permissions, Options};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::Value;

pub fn check_source(
    rel: &str,
    source: &str,
    policy: Unanalyzable,
    options: &Options,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let locations = crate::job_lines::collect(source);
    let value: Value = match serde_yaml::from_str(source) {
        Ok(value) => value,
        Err(error) => {
            diagnostics.unanalyzable(
                policy,
                unresolved(
                    rel,
                    error.location().map_or(1, |location| location.line()),
                    "unanalyzable",
                    &format!("invalid YAML ({error})"),
                ),
            );
            return diagnostics;
        }
    };
    let Some(root) = value.as_mapping() else {
        diagnostics.unanalyzable(
            policy,
            unresolved(rel, 1, "unanalyzable", "workflow is not a mapping"),
        );
        return diagnostics;
    };
    let root_permission = root.get(key("permissions"));
    let summary = root_permission
        .map(permissions::inspect)
        .unwrap_or_default();
    if summary.unresolved || root.contains_key(key("<<")) {
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                locations.permissions_line(),
                "unanalyzable",
                "workflow permissions are not fully static",
            ),
        );
    }
    if options.require_workflow_permissions
        && root_permission.is_none()
        && !root.contains_key(key("<<"))
    {
        diagnostics
            .findings
            .push(missing_workflow(rel, locations.jobs_line()));
    }
    let Some(jobs_value) = root.get(key("jobs")) else {
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                locations.jobs_line(),
                "unanalyzable",
                "workflow has no jobs to analyze",
            ),
        );
        return diagnostics;
    };
    let Some(jobs) = jobs_value.as_mapping() else {
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                locations.jobs_line(),
                "unanalyzable",
                "jobs is not a mapping",
            ),
        );
        return diagnostics;
    };
    if jobs.is_empty() {
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                locations.jobs_line(),
                "unanalyzable",
                "workflow has no jobs to analyze",
            ),
        );
    }
    let ctx = JobCtx {
        rel,
        has_root_permission: root_permission.is_some(),
        has_root_merge: root.contains_key(key("<<")),
        summary: &summary,
        locations: &locations,
        policy,
        options,
    };
    for (job_key, job_value) in jobs {
        if job_key.as_str() == Some("<<") {
            diagnostics.unanalyzable(
                policy,
                unresolved(
                    rel,
                    locations.jobs_line(),
                    "unanalyzable",
                    "jobs merge may supply additional jobs",
                ),
            );
            continue;
        }
        let Some(job_id) = job_key.as_str() else {
            diagnostics.unanalyzable(
                policy,
                unresolved(
                    rel,
                    locations.jobs_line(),
                    "unanalyzable",
                    "job name is not a string",
                ),
            );
            continue;
        };
        check_job(&ctx, job_id, job_value, &mut diagnostics);
    }
    diagnostics
}

fn key(name: &str) -> Value {
    Value::String(name.to_owned())
}
