use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleFinding {
    pub rule: String,
    pub file: String,
    pub line: usize,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub import: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Structured reasons the rule could not prove its result; empty for ordinary findings.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub causes: Vec<FindingCause>,
    /// Every uncovered changed line behind a `coverage-patch` finding, sorted; empty for other rules.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uncovered_lines: Vec<usize>,
}

/// One uncertainty cause behind a finding. Lint prerequisites name the dependent analyzer in `callee`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindingCause {
    pub kind: &'static str,
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub callee: Option<String>,
    pub detail: String,
}

pub fn sort_findings(findings: &mut Vec<RuleFinding>) {
    findings.sort();
    findings.dedup();
}

/// Leaves one finding where several differ only in their target, and joins the targets.
///
/// With a custom message two findings on a line can read the same. Baseline rows written before
/// these findings had a target count them once.
pub fn join_targets(findings: &mut Vec<RuleFinding>) {
    sort_findings(findings);
    let mut joined: Vec<RuleFinding> = Vec::with_capacity(findings.len());
    for finding in findings.drain(..) {
        let same = joined
            .iter_mut()
            .rev()
            .take_while(|kept| reads_the_same(kept, &finding))
            .find(|kept| is_subject(&kept.target) && is_subject(&finding.target));
        match same
            .and_then(|kept| kept.target.as_mut())
            .zip(finding.target.as_ref())
        {
            Some((subjects, subject)) => {
                subjects.push_str("; ");
                subjects.push_str(subject);
            }
            None => joined.push(finding),
        }
    }
    *findings = joined;
}

fn is_subject(target: &Option<String>) -> bool {
    target
        .as_deref()
        .is_some_and(|target| target != "unanalyzable")
}

fn reads_the_same(left: &RuleFinding, right: &RuleFinding) -> bool {
    let text = |finding: &RuleFinding| RuleFinding {
        target: None,
        ..finding.clone()
    };
    text(left) == text(right)
}

pub fn sort_by_file(findings: &mut [RuleFinding]) {
    findings.sort_by(|a, b| a.file.cmp(&b.file));
}

pub fn sort_by_file_and_message(findings: &mut [RuleFinding]) {
    findings.sort_by(|a, b| a.file.cmp(&b.file).then(a.message.cmp(&b.message)));
}
