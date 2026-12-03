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

    pub(in crate::codebase::rules::github_actions_runner_policy) fn mark_incomplete_reported(
        &mut self,
    ) -> bool {
        if self.incomplete_reported {
            return false;
        }
        self.incomplete_reported = true;
        true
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
    let mut checked = BTreeSet::new();
    for label in labels {
        let Some(configured) = opts.restricted_label_index.get(&label.to_ascii_lowercase()) else {
            continue;
        };
        if let Some(policy) = opts.restricted_labels.get(configured).filter(|_| checked.insert(configured)) {
            check_restricted_label(ctx, label, policy, budget, diagnostics);
        }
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
            return exhaust(budget);
        }
        let mapping_width = doc
            .mapping(step)
            .map_or(1, |fields| fields.len().saturating_add(1));
        if !budget.examine(mapping_width) {
            return exhaust(budget);
        }
        if let Some(raw_uses) = doc.field(step, "uses").and_then(|id| doc.scalar(id)) {
            if !budget.examine(raw_uses.len().saturating_add(1)) {
                return exhaust(budget);
            }
            let uses = raw_uses.trim();
            let mut matched = None;
            for prefix in &policy.disallowed_action_prefixes {
                if !budget.examine(prefix.len().saturating_add(1)) {
                    return exhaust(budget);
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
                    return exhaust(budget);
                }
                budget.findings += 1;
                let shown_job = bounded_text(job_id, 128);
                let shown_label = bounded_text(label, 128);
                let shown_action = bounded_text(uses, 256);
                let shown_prefix = bounded_text(prefix, 128);
                diagnostics.findings.push(finding(
                    rel,
                    WorkflowLocations::step_uses_line(doc, job, steps_id, step),
                    &shown_job,
                    format!(
                        "job `{shown_job}` runs on restricted runner label `{shown_label}` and uses disallowed action `{shown_action}` (matches prefix `{shown_prefix}`). Move the job to an unrestricted runner or replace the action."
                    ),
                ));
            }
        } else if doc.field(step, "<<").is_some() {
            if budget.findings >= budget.max_findings {
                return exhaust(budget);
            }
            budget.findings += 1;
            let shown_job = bounded_text(job_id, 128);
            diagnostics.unanalyzable(
                ctx.unanalyzable,
                finding(
                    rel,
                    WorkflowLocations::step_uses_line(doc, job, steps_id, step),
                    &shown_job,
                    format!(
                        "job `{shown_job}` runs on restricted runner label `{}` and step {} uses a YAML merge key that may supply `uses`.",
                        bounded_text(label, 128),
                        index + 1
                    ),
                ),
            );
        }
    }
}

fn exhaust(budget: &mut RestrictedActionBudget) {
    budget.exhausted = true;
}

fn bounded_text(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let end = value.floor_char_boundary(max_bytes.saturating_sub(3));
    format!("{}…", &value[..end])
}
