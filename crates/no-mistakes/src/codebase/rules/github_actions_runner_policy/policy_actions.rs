use super::super::locations::WorkflowLocations;
use super::super::options::{
    label_identity, ordinal_uppercase, CompiledOptions, RestrictedLabelPolicy,
};
use super::super::scan::{classify_suppression, finding};
use super::RestrictedJobCtx;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
#[path = "policy_action_budget.rs"]
mod action_budget;
#[path = "policy_action_reference.rs"]
mod action_reference;
use action_reference::normalized_repository_action;
pub(in crate::codebase::rules::github_actions_runner_policy) use action_budget::RestrictedActionBudget;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeSet;
use std::path::Path;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(in crate::codebase::rules::github_actions_runner_policy) fn check_restricted_labels(
    ctx: &RestrictedJobCtx<'_>,
    labels: &BTreeSet<String>,
    opts: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut budget = RestrictedActionBudget::default();
    check_restricted_labels_inner(ctx, labels, opts, &mut budget, diagnostics, None);
}

pub(in crate::codebase::rules::github_actions_runner_policy) fn check_restricted_labels_with_budget(
    ctx: &RestrictedJobCtx<'_>,
    labels: &BTreeSet<String>,
    opts: &CompiledOptions,
    budget: &mut RestrictedActionBudget,
    diagnostics: &mut AnalysisDiagnostics,
    root: &Path,
    sources: &SourceStore,
) {
    check_restricted_labels_inner(
        ctx,
        labels,
        opts,
        budget,
        diagnostics,
        Some((root, sources)),
    );
}

fn check_restricted_labels_inner(
    ctx: &RestrictedJobCtx<'_>,
    labels: &BTreeSet<String>,
    opts: &CompiledOptions,
    budget: &mut RestrictedActionBudget,
    diagnostics: &mut AnalysisDiagnostics,
    suppression: Option<(&Path, &SourceStore)>,
) {
    let mut checked = BTreeSet::new();
    for label in labels {
        let Some(configured) = opts.restricted_label_index.get(&label_identity(label)) else {
            continue;
        };
        if let Some(policy) = opts
            .restricted_labels
            .get(configured)
            .filter(|_| checked.insert(configured))
        {
            check_restricted_label(ctx, label, policy, budget, diagnostics, suppression);
        }
    }
}

fn check_restricted_label(
    ctx: &RestrictedJobCtx<'_>,
    label: &str,
    policy: &RestrictedLabelPolicy,
    budget: &mut RestrictedActionBudget,
    diagnostics: &mut AnalysisDiagnostics,
    suppression: Option<(&Path, &SourceStore)>,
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
    if policy.disallowed_action_prefixes.is_empty() || budget.exhausted() {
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
            return budget.exhaust();
        }
        let mapping_width = doc
            .mapping(step)
            .map_or(1, |fields| fields.len().saturating_add(1));
        if !budget.examine(mapping_width) {
            return budget.exhaust();
        }
        if let Some(raw_uses) = doc.field(step, "uses").and_then(|id| doc.scalar(id)) {
            if !budget.examine(raw_uses.len().saturating_add(1)) {
                return budget.exhaust();
            }
            let uses = raw_uses.trim();
            let normalized = normalized_repository_action(uses);
            let mut matched = None;
            'prefixes: for prefix in &policy.disallowed_action_prefixes {
                for reference in std::iter::once(uses).chain(normalized.as_deref()) {
                    if !budget.examine(prefix.len().saturating_add(1)) {
                        return budget.exhaust();
                    }
                    let mut folded_uses = reference.chars().map(ordinal_uppercase);
                    if prefix
                        .chars()
                        .map(ordinal_uppercase)
                        .all(|expected| folded_uses.next() == Some(expected))
                    {
                        matched = Some(prefix);
                        break 'prefixes;
                    }
                }
            }
            if let Some(prefix) = matched {
                let shown_job = bounded_text(job_id, 128);
                let shown_label = bounded_text(label, 128);
                let shown_action = bounded_text(uses, 256);
                let shown_prefix = bounded_text(prefix, 128);
                let candidate = finding(
                    rel,
                    WorkflowLocations::step_uses_line(doc, job, steps_id, step),
                    &shown_job,
                    format!(
                        "job `{shown_job}` runs on restricted runner label `{shown_label}` and uses disallowed action `{shown_action}` (matches prefix `{shown_prefix}`). Move the job to an unrestricted runner or replace the action."
                    ),
                );
                if let Some(mut record) = suppression
                    .and_then(|(root, sources)| {
                        classify_suppression(root, sources, &candidate, false)
                    })
                {
                    if budget.record_suppressed(&mut record) {
                        diagnostics.suppressed.push(record);
                    }
                    continue;
                }
                if budget.record_finding() {
                    diagnostics.findings.push(candidate);
                } else {
                    budget.drop_known_action();
                }
            }
        } else if ctx.unanalyzable != Unanalyzable::Ignore && doc.field(step, "<<").is_some() {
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

fn bounded_text(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let end = value.floor_char_boundary(max_bytes.saturating_sub(3));
    format!("{}…", &value[..end])
}
