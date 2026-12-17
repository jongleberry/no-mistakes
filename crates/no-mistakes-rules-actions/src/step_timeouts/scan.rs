use super::options::CompiledOptions;
use super::steps::scan_steps;
use super::yaml::{finding, StepLocations};
use super::RULE_ID;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use serde_yaml::Value;
use std::collections::BTreeSet;

pub fn check_parsed(
    rel: &str,
    source: &str,
    value: &Value,
    opts: &CompiledOptions,
) -> AnalysisDiagnostics {
    let jobs = value.get("jobs").and_then(Value::as_mapping);
    let mut diag = AnalysisDiagnostics::default();
    let mut used = BTreeSet::new();
    let locations = StepLocations::new(source);
    if let Some(jobs) = jobs {
        for (job_id, job) in jobs {
            let (Some(job_id), Some(job)) = (job_id.as_str(), job.as_mapping()) else {
                continue;
            };
            if job.contains_key(Value::String("uses".into())) {
                continue;
            }
            let Some(steps) = job.get("steps").and_then(Value::as_sequence) else {
                continue;
            };
            scan_steps(rel, job_id, steps, opts, &locations, &mut diag, &mut used);
        }
    }
    for key in opts.allow_by_file.get(rel).into_iter().flatten() {
        if !used.contains(key) {
            diag.findings.push(finding(
                rel,
                1,
                format!("{rel}: stale {RULE_ID} allow entry `{key}`"),
                Some(key),
            ));
        }
    }
    diag
}

pub fn append_duplicate_allows(rel: &str, opts: &CompiledOptions, diag: &mut AnalysisDiagnostics) {
    for key in opts.duplicate_by_file.get(rel).into_iter().flatten() {
        diag.findings.push(finding(
            rel,
            1,
            format!("{rel}: duplicate {RULE_ID} allow entry `{key}`"),
            Some(key),
        ));
    }
}

#[cfg(test)]
mod tests;
