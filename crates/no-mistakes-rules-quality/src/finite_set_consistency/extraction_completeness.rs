use super::{extract, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(super) fn has_unsuppressed_issues(
    root: &Path,
    set: &extract::ExtractedSet,
    sources: &dyn super::FiniteSetInputs,
) -> bool {
    let mut findings = set
        .issues
        .iter()
        .map(|issue| RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: issue.file.clone(),
            line: issue.line,
            message: issue.message.clone(),
            import: None,
            target: issue.target.clone(),
        })
        .collect::<Vec<_>>();
    sources.suppress(root, &mut findings);
    !findings.is_empty()
}
