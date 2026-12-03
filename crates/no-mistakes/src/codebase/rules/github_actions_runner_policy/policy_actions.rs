use super::super::locations::WorkflowLocations;
use super::super::options::{CompiledOptions, RestrictedLabelPolicy};
use super::super::scan::finding;
use super::RestrictedJobCtx;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeSet;

const MAX_ACTION_WORK: usize = 1024 * 1024;
const MAX_ACTION_FINDINGS: usize = 128;

pub(in crate::codebase::rules::github_actions_runner_policy) struct RestrictedActionBudget {
    remaining_work: usize,
    findings: usize,
    max_findings: usize,
    exhausted: bool,
    incomplete_reported: bool,
}

impl Default for RestrictedActionBudget {
    fn default() -> Self {
        Self::with_limits(MAX_ACTION_WORK, MAX_ACTION_FINDINGS)
    }
}

impl RestrictedActionBudget {
    pub(in crate::codebase::rules::github_actions_runner_policy) fn with_limits(
        work: usize,
        findings: usize,
    ) -> Self {
        Self {
            remaining_work: work,
            findings: 0,
            max_findings: findings,
            exhausted: false,
            incomplete_reported: false,
        }
    }

    pub(in crate::codebase::rules::github_actions_runner_policy) fn exhausted(&self) -> bool {
        self.exhausted
    }

    fn examine(&mut self, work: usize) -> bool {
        let Some(remaining) = self.remaining_work.checked_sub(work) else {
            self.exhausted = true;
            return false;
        };
        self.remaining_work = remaining;
        true
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(in crate::codebase::rules::github_actions_runner_policy) fn check_restricted_labels(
    ctx: &RestrictedJobCtx<'_>,
    labels: &BTreeSet<String>,
    opts: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut budget = RestrictedActionBudget::default();
    check_restricted_labels_with_budget(ctx, labels, opts, &mut budget, diagnostics);
}

pub(in crate::codebase::rules::github_actions_runner_policy) fn check_restricted_labels_with_budget(
    ctx: &RestrictedJobCtx<'_>,
    labels: &BTreeSet<String>,
    opts: &CompiledOptions,
    budget: &mut RestrictedActionBudget,
    diagnostics: &mut AnalysisDiagnostics,
) {
    for label in labels {
        let Some(configured) = opts.restricted_label_index.get(&label.to_ascii_lowercase()) else {
            continue;
        };
        let Some(policy) = opts.restricted_labels.get(configured) else {
            continue;
        };
        check_restricted_label(ctx, label, policy, budget, diagnostics);
    }
}

fn check_restricted_label(
    ctx: &RestrictedJobCtx<'_>,
    label: &str,
    policy: &RestrictedLabelPolicy,
    budget: &mut RestrictedActionBudget,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let (rel, job_id, job, locations) = (ctx.rel, ctx.job_id, ctx.job, ctx.locations);
    if policy.disallow_services && ctx.doc.field(job, "services").is_some() {
        diagnostics.findings.push(finding(
            rel,
            locations.services_line(job_id),
            job_id,
            format!(
                "job `{job_id}` runs on restricted runner label `{label}` and must not declare `services`. Move the job to an unrestricted runner or remove `services`."
            ),
        ));
    }
    if policy.disallowed_action_prefixes.is_empty() || budget.exhausted {
        return;
    }
    let doc = ctx.doc;
    let Some(steps_id) = doc.field(job, "steps") else {
        return;
    };
    let Some(steps) = doc.sequence(steps_id) else {
        return;
    };
    for (index, &step) in steps.iter().enumerate() {
        if !budget.examine(1) {
            return report_incomplete(ctx, job_id, step, steps_id, budget, diagnostics);
        }
        if let Some(raw_uses) = doc.field(step, "uses").and_then(|id| doc.scalar(id)) {
            if !budget.examine(raw_uses.len().saturating_add(1)) {
                return report_incomplete(ctx, job_id, step, steps_id, budget, diagnostics);
            }
            let uses = raw_uses.trim();
            let mut matched = None;
            for prefix in &policy.disallowed_action_prefixes {
                if !budget.examine(prefix.len().saturating_add(1)) {
                    return report_incomplete(ctx, job_id, step, steps_id, budget, diagnostics);
                }
                if uses
                    .get(..prefix.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
                {
                    matched = Some(prefix);
                    break;
                }
            }
            if let Some(prefix) = matched {
                if budget.findings >= budget.max_findings {
                    return report_incomplete(ctx, job_id, step, steps_id, budget, diagnostics);
                }
                budget.findings += 1;
                let shown = &uses[..uses.floor_char_boundary(1024)];
                diagnostics.findings.push(finding(
                    rel,
                    WorkflowLocations::step_uses_line(doc, job, steps_id, step),
                    job_id,
                    format!(
                        "job `{job_id}` runs on restricted runner label `{label}` and uses disallowed action `{shown}` (matches prefix `{prefix}`). Move the job to an unrestricted runner or replace the action."
                    ),
                ));
            }
        } else if doc.field(step, "<<").is_some() {
            if budget.findings >= budget.max_findings {
                return report_incomplete(ctx, job_id, step, steps_id, budget, diagnostics);
            }
            budget.findings += 1;
            diagnostics.unanalyzable(
                ctx.unanalyzable,
                finding(
                    rel,
                    WorkflowLocations::step_uses_line(doc, job, steps_id, step),
                    job_id,
                    format!(
                        "job `{job_id}` runs on restricted runner label `{label}` and step {} uses a YAML merge key that may supply `uses`.",
                        index + 1
                    ),
                ),
            );
        }
    }
}

fn report_incomplete(
    ctx: &RestrictedJobCtx<'_>,
    job_id: &str,
    step: usize,
    steps_id: usize,
    budget: &mut RestrictedActionBudget,
    diagnostics: &mut AnalysisDiagnostics,
) {
    budget.exhausted = true;
    if budget.incomplete_reported {
        return;
    }
    budget.incomplete_reported = true;
    diagnostics.unanalyzable(
        ctx.unanalyzable,
        finding(
            ctx.rel,
            WorkflowLocations::step_uses_line(ctx.doc, ctx.job, steps_id, step),
            job_id,
            format!("job `{job_id}` restricted action checks exceeded their per-workflow budget; remaining actions could not be checked."),
        ),
    );
}
