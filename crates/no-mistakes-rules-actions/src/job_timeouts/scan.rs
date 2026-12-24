use super::yaml::{finding, timeout_minutes};
use super::CompiledOptions;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::Value;
use std::collections::BTreeSet;

pub fn check_parsed(
    rel: &str,
    source: &str,
    value: &Value,
    opts: &CompiledOptions,
) -> Vec<RuleFinding> {
    let Some(jobs) = value.get("jobs").and_then(Value::as_mapping) else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut used_allow = BTreeSet::new();
    let job_lines = crate::job_lines::collect(source);
    for (key, job) in jobs {
        let Some(job_id) = key.as_str() else {
            continue;
        };
        let Some(job) = job.as_mapping() else {
            continue;
        };
        if job.contains_key(Value::String("uses".to_string())) {
            continue;
        }
        findings.extend(check_job(
            rel,
            source,
            job_id,
            job,
            opts,
            &mut used_allow,
            &job_lines,
        ));
    }
    for allowed in opts.allow.keys() {
        if used_allow.contains(allowed) || !allowed.starts_with(&format!("{rel}#")) {
            continue;
        }
        findings.push(finding(
            rel,
            1,
            format!("stale github-actions-job-timeouts allow entry `{allowed}`"),
            allowed,
        ));
    }
    findings
}

fn check_job(
    rel: &str,
    source: &str,
    job_id: &str,
    job: &serde_yaml::Mapping,
    opts: &CompiledOptions,
    used_allow: &mut BTreeSet<String>,
    job_lines: &crate::job_lines::Locations,
) -> Vec<RuleFinding> {
    let allow_key = format!("{rel}#{job_id}");
    let line = job_lines.line(job_id);
    let Some(raw) = job.get(Value::String("timeout-minutes".to_string())) else {
        return vec![finding(
            rel,
            line,
            format!("{rel}: job \"{job_id}\" has no timeout-minutes (defaults to GitHub's 6-hour ceiling); add a literal number"),
            job_id,
        )];
    };
    let Some(minutes) = timeout_minutes(raw) else {
        return vec![finding(
            rel,
            line,
            format!("{rel}: job \"{job_id}\" timeout-minutes has no supported literal upper bound"),
            job_id,
        )];
    };
    let mut findings = cap_findings(rel, line, job_id, minutes, &allow_key, opts, used_allow);
    if opts.reject_step_exceeding_job {
        findings.extend(super::step_comparison::findings(
            rel,
            source,
            job_id,
            job,
            minutes,
            opts.partner_cap,
            line,
        ));
    }
    if opts.reject_job_at_or_above_step_sum {
        findings.extend(super::step_sum::finding(rel, line, job_id, job, minutes));
    }
    findings
}

fn cap_findings(
    rel: &str,
    line: usize,
    job_id: &str,
    minutes: u64,
    allow_key: &str,
    opts: &CompiledOptions,
    used_allow: &mut BTreeSet<String>,
) -> Vec<RuleFinding> {
    let Some(cap) = opts.max_minutes else {
        return Vec::new();
    };
    if minutes <= cap {
        return Vec::new();
    }
    if let Some(allowed) = opts.allow.get(allow_key) {
        used_allow.insert(allow_key.to_string());
        if allowed.is_none_or(|max| minutes <= max) {
            return Vec::new();
        }
        return vec![finding(
            rel,
            line,
            format!(
                "{rel}: job \"{job_id}\" timeout-minutes is {minutes}, exceeding its allowlisted max of {}",
                allowed.unwrap()
            ),
            job_id,
        )];
    }
    vec![finding(
        rel,
        line,
        format!("{rel}: job \"{job_id}\" timeout-minutes is {minutes}, over the {cap}-minute cap"),
        job_id,
    )]
}
