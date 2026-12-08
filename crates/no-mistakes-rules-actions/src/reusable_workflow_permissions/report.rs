use super::{CalleeError, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn record_outcome(
    result: &mut AnalysisDiagnostics,
    policy: Unanalyzable,
    rel: &str,
    line: usize,
    name: &str,
    target: &str,
    outcome: Result<Vec<String>, CalleeError>,
) {
    match outcome {
        Ok(missing) if !missing.is_empty() => result.findings.push(finding(
            rel,
            line,
            name,
            format!(
                "job `{name}` calls `{target}` without granting {}. Grant only the required scopes on the calling job or reduce the called workflow's request.",
                missing.join(", ")
            ),
        )),
        Ok(_) => {}
        Err(CalleeError::OutsideCheckout) => result.unanalyzable(
            policy,
            finding(
                rel,
                line,
                name,
                format!(
                    "cannot compare permissions for job `{name}` calling `{target}` (local workflow resolves outside the checkout). Ensure the called workflow resolves inside the checkout and uses explicit permissions."
                ),
            ),
        ),
        Err(CalleeError::Reason(reason)) => result.unanalyzable(
            policy,
            finding(
                rel,
                line,
                name,
                format!(
                    "cannot compare permissions for job `{name}` calling `{target}` ({reason}). Use explicit permissions and a readable local workflow."
                ),
            ),
        ),
    }
}

fn finding(rel: &str, line: usize, job: &str, detail: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: rel.into(),
        line,
        message: format!("{rel}:{line}: {detail}"),
        import: None,
        target: Some(job.into()),
    }
}
