use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{invalid, nonblank, option};

pub fn parse_workflow_or_job_key(
    rule_id: &str,
    field: &str,
    target: &str,
) -> Result<(String, Option<String>)> {
    let path = option(field).key(target);
    nonblank(rule_id, path.clone(), target)?;
    if target.trim() != target {
        return Err(invalid(
            rule_id,
            path,
            "must not have leading or trailing whitespace",
        ));
    }
    if crate::download_integrity::gha_kind(target) == Some(false) {
        return Ok((target.to_owned(), None));
    }
    let Some((workflow, job)) = target.rsplit_once('#') else {
        return Err(invalid(
            rule_id,
            path,
            "must select a direct workflow path under `.github/workflows/*.yml` or `.yaml`",
        ));
    };
    if crate::download_integrity::gha_kind(workflow) != Some(false) {
        return Err(invalid(
            rule_id,
            path,
            "must select a direct workflow path under `.github/workflows/*.yml` or `.yaml`",
        ));
    }
    if !is_valid_job_id(job) {
        return Err(invalid(
            rule_id,
            path,
            "job selector key must be `workflow-path#job-id` with a valid GitHub Actions job ID",
        ));
    }
    Ok((workflow.to_owned(), Some(job.to_owned())))
}

pub fn is_valid_job_id(job: &str) -> bool {
    let mut bytes = job.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}
