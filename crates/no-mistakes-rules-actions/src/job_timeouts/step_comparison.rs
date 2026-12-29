use super::yaml::{finding, step_label, timeout_minutes};
use crate::workflow_step_lines::first_key_line;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::Value;

pub(super) fn findings(
    rel: &str,
    source: &str,
    job_id: &str,
    job: &serde_yaml::Mapping,
    job_timeout: u64,
    partner_cap: Option<u64>,
    job_line: usize,
) -> Vec<RuleFinding> {
    let Some(steps) = job
        .get(Value::String("steps".to_string()))
        .and_then(Value::as_sequence)
    else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        let Some(step) = step.as_mapping() else {
            continue;
        };
        // The partner checks executable steps only; keep malformed mappings here.
        if partner_cap.is_some_and(|cap| job_timeout >= cap)
            && ["run", "uses", "wait", "wait-all"]
                .iter()
                .any(|key| step.contains_key(*key))
        {
            continue;
        }
        let Some(raw) = step.get(Value::String("timeout-minutes".to_string())) else {
            continue;
        };
        let problem = match timeout_minutes(raw) {
            None => "has no supported literal upper bound".to_owned(),
            Some(minutes) if minutes > job_timeout => {
                format!("is {minutes}, exceeding its job timeout of {job_timeout}")
            }
            Some(_) => continue,
        };
        let label = step_label(step, index);
        // The lookup parses the workflow again, so only a finding pays for it.
        // Aliased `steps:` sequences have no step lines of their own; use the job.
        let line = first_key_line(source, job_id, index, &["timeout-minutes"]).max(job_line);
        findings.push(finding(
            rel,
            line,
            format!("{rel}: job \"{job_id}\" step \"{label}\" timeout-minutes {problem}"),
            job_id,
        ));
    }
    findings
}
