use super::{label_identity, Options, RULE_ID, parse_required_job_key, parse_workflow_job};
use crate::codebase::rules::validate_options::checks::{invalid, nonblank, option};
use anyhow::Result;
use globset::Glob;
use std::collections::BTreeMap;

pub(super) fn validate_options(options: &Options) -> Result<()> {
    if let Some(labels) = &options.allowed_labels {
        if labels.is_empty() {
            return Err(invalid(
                RULE_ID,
                option("allowedLabels"),
                "must list at least one runner label when specified",
            ));
        }
        for (index, label) in labels.iter().enumerate() {
            nonblank(RULE_ID, option("allowedLabels").index(index), label)?;
        }
    }
    let mut seen_required = BTreeMap::new();
    for (key, label) in &options.required_jobs {
        let Some(parsed) = parse_required_job_key(key) else {
            return Err(invalid(
                RULE_ID,
                option("requiredJobs").key(key),
                "must be a non-empty job ID or `<workflow-file>:<job-id>` (such as `ci.yml:test`)",
            ));
        };
        nonblank(RULE_ID, option("requiredJobs").key(key), label)?;
        let trimmed = label.trim();
        if let Some(prev) = seen_required
            .insert(parsed, trimmed)
            .filter(|p| *p != trimmed)
        {
            let msg = format!(
                "conflicts with another selector for the same job (`{prev}` vs `{trimmed}`)"
            );
            return Err(invalid(RULE_ID, option("requiredJobs").key(key), msg));
        }
    }
    let mut seen_exact = BTreeMap::new();
    for (label, entries) in &options.exact_label_jobs {
        check_unique_label(&mut seen_exact, "exactLabelJobs", label)?;
        for (index, entry) in entries.iter().enumerate() {
            if parse_workflow_job(entry).is_none() {
                return Err(invalid(
                    RULE_ID,
                    option("exactLabelJobs").key(label).index(index),
                    "must select a job as `<workflow-file>:<job-id>` (such as `ci.yml:test`)",
                ));
            }
        }
    }
    let mut seen_restricted = BTreeMap::new();
    for (label, policy) in &options.restricted_labels {
        check_unique_label(&mut seen_restricted, "restrictedLabels", label)?;
        for (index, prefix) in policy.disallowed_action_prefixes.iter().enumerate() {
            let path = option("restrictedLabels")
                .key(label)
                .key("disallowedActionPrefixes");
            nonblank(RULE_ID, path.index(index), prefix)?;
        }
    }
    for (index, pattern) in options.exclude_paths.iter().enumerate() {
        Glob::new(pattern)
            .map_err(|error| invalid(RULE_ID, option("excludePaths").index(index), error))?;
    }
    Ok(())
}

fn check_unique_label<'a>(
    seen: &mut BTreeMap<String, &'a str>,
    opt: &str,
    label: &'a str,
) -> Result<()> {
    nonblank(RULE_ID, option(opt), label)?;
    if let Some(prev) = seen.insert(label_identity(label.trim()), label) {
        return Err(invalid(
            RULE_ID,
            option(opt).key(label),
            format!("conflicts with `{prev}` (same normalized runner label)"),
        ));
    }
    Ok(())
}
