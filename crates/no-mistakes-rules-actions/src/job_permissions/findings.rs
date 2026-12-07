use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn inherited(rel: &str, line: usize, job: &str, grants: &[String]) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line,
        message: format!(
            "{rel}:{line}: job `{job}` inherits workflow-level write permissions ({}) without its own permissions. Move the write scopes to jobs that need them or declare explicit job permissions; inherited write access also flows to reusable workflows.",
            grants.join(", ")
        ),
        import: None,
        target: Some(job.to_owned()),
        uncovered_lines: Vec::new(),
    }
}

pub(super) fn exceeds_ceiling(
    rel: &str,
    line: usize,
    job: &str,
    inherited_from_workflow: bool,
    violations: &[String],
) -> RuleFinding {
    let source = if inherited_from_workflow {
        "inherits workflow permissions exceeding"
    } else {
        "declares permissions exceeding"
    };
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line,
        message: format!(
            "{rel}:{line}: job `{job}` {source} the configured permission ceiling ({}). Narrow the job permissions or raise the configured ceiling.",
            violations.join(", ")
        ),
        import: None,
        target: Some(job.to_owned()),
        uncovered_lines: Vec::new(),
    }
}

pub fn unresolved(rel: &str, line: usize, job: &str, reason: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line,
        message: format!(
            "{rel}:{line}: cannot determine job permissions ({reason}). Use literal permission values and a mapping of jobs so inherited write access can be checked."
        ),
        import: None,
        target: Some(job.to_owned()),
        uncovered_lines: Vec::new(),
    }
}

pub(super) fn missing_workflow(rel: &str, line: usize) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line,
        message: format!(
            "{rel}:{line}: workflow has no top-level permissions declaration. Add permissions: {{}} and grant each job the scopes it needs."
        ),
        import: None,
        target: Some("workflow".to_owned()),
    }
}
