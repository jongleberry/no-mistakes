//! Identical findings are numbered, then all of them are sorted.
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;

pub(in crate::codebase::rules::forbidden_calls) fn finish(findings: Vec<(u32, RuleFinding)>) -> Vec<RuleFinding> {
    let mut totals = BTreeMap::new();
    for (_, finding) in &findings {
        *totals.entry(finding.clone()).or_insert(0usize) += 1;
    }
    let mut seen = BTreeMap::new();
    let mut findings = findings
        .into_iter()
        .map(|(_, mut finding)| {
            if totals.get(&finding).copied().unwrap_or_default() > 1 {
                let occurrence = seen.entry(finding.clone()).or_insert(0usize);
                *occurrence += 1;
                finding.message = format!("{} (occurrence {})", finding.message, occurrence);
            }
            finding
        })
        .collect::<Vec<_>>();
    findings.sort_by(|left, right| {
        (&left.file, left.line, &left.message, &left.target).cmp(&(
            &right.file,
            right.line,
            &right.message,
            &right.target,
        ))
    });
    findings
}
