use super::{
    callers::WorkflowCallers,
    step::{collect_step_filters_with_sources, StepContext},
    CiFilter, RuleFinding, WorkflowSelector,
};
use no_mistakes_rule_kernel::source_access::RuleSources;
use serde_yaml::Value;

pub(super) fn from_value<S: RuleSources>(
    root: &std::path::Path,
    (rel, value): (&str, &Value),
    callers: &WorkflowCallers<'_>,
    selectors: &[WorkflowSelector],
    sources: &S,
) -> (Vec<CiFilter>, Vec<RuleFinding>) {
    let mut filters = Vec::new();
    let mut findings = Vec::new();
    let Some(jobs) = value.get("jobs").and_then(Value::as_mapping) else {
        return (filters, findings);
    };
    let triggers = callers.triggers(rel, value);
    for (job_key, job) in jobs {
        let job_id = job_key.as_str().unwrap_or_default();
        let Some(steps) = job.get("steps").and_then(Value::as_sequence) else {
            continue;
        };
        for step in steps {
            let step_id = step.get("id").and_then(Value::as_str).unwrap_or_default();
            if !selectors.is_empty()
                && !selectors.iter().any(|selector| {
                    (selector.path.is_empty() || selector.path == rel)
                        && (selector.job.is_empty() || selector.job == job_id)
                        && (selector.step_id.is_empty() || selector.step_id == step_id)
                })
            {
                continue;
            }
            collect_step_filters_with_sources(
                root,
                StepContext {
                    rel,
                    job_id,
                    step_id,
                    triggers: &triggers,
                },
                step,
                sources,
                &mut filters,
                &mut findings,
            );
        }
    }
    (filters, findings)
}
