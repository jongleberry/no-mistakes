use super::*;
use super::super::finding;

#[test]
fn retained_budget_preserves_prior_findings_across_jobs_and_channels() {
    let report = |line| finding("ci.yml", line, "job", "example diagnostic".into());
    let size = std::mem::size_of::<RuleFinding>()
        + report(1).file.len()
        + report(1).rule.len()
        + report(1).message.len()
        + report(1).target.unwrap().len();
    let mut budget = DiagnosticBudget { retained_findings: 0, retained_advisories: 0, remaining: Some(size) };
    let mut diagnostics = AnalysisDiagnostics::default();
    diagnostics.findings.push(report(1));
    budget.retain_new(&mut diagnostics);
    assert!(!budget.exhausted());
    diagnostics.findings.push(report(2));
    diagnostics.advisories.push(report(3));
    budget.retain_new(&mut diagnostics);
    assert!(budget.exhausted());
    assert_eq!(diagnostics.findings, [report(1)]);
    assert!(diagnostics.advisories.is_empty());
}
