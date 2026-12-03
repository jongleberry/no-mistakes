use super::*;

#[test]
fn retained_budget_preserves_prior_findings_across_jobs_and_channels() {
    let report = |line| finding("ci.yml", line, "job", "example diagnostic".into());
    let size = std::mem::size_of::<RuleFinding>()
        + report(1).file.len()
        + report(1).rule.len()
        + report(1).message.len()
        + report(1).target.unwrap().len();
    let mut budget = DiagnosticBudget { remaining: Some(size), ..DiagnosticBudget::default() };
    let mut diagnostics = AnalysisDiagnostics::default();
    diagnostics.findings.push(report(1));
    budget.retain_new(&mut diagnostics);
    budget.report_overflow("ci.yml", Unanalyzable::Report, &mut diagnostics);
    assert_eq!(diagnostics.findings, [report(1)]);
    diagnostics.findings.push(report(2));
    diagnostics.advisories.push(report(3));
    budget.retain_new(&mut diagnostics);
    assert!(budget.remaining.is_none());
    assert_eq!(diagnostics.findings, [report(1)]);
    assert!(diagnostics.advisories.is_empty());
}

#[test]
fn overflow_preserves_the_blocking_status_of_discarded_findings() {
    for policy in [Unanalyzable::Report, Unanalyzable::Advise, Unanalyzable::Ignore] {
        for drop_blocking in [true, false] {
            let mut budget = DiagnosticBudget { remaining: Some(0), ..DiagnosticBudget::default() };
            let mut diagnostics = AnalysisDiagnostics::default();
            let advisory = finding("ci.yml", 2, "job", "unresolved runner".into());
            diagnostics.advisories.push(advisory);
            budget.retain_new(&mut diagnostics);
            if drop_blocking {
                let violation = finding("ci.yml", 3, "job", "disallowed runner".into());
                diagnostics.findings.push(violation);
                budget.retain_new(&mut diagnostics);
            }
            budget.report_overflow("ci.yml", policy, &mut diagnostics);
            let expected = if drop_blocking || matches!(policy, Unanalyzable::Report) {
                &diagnostics.findings
            } else {
                &diagnostics.advisories
            };
            assert_eq!(expected.len(), usize::from(drop_blocking || !matches!(policy, Unanalyzable::Ignore)));
            assert!(expected.iter().all(|item| item.line == 0));
            assert_eq!(diagnostics.findings.len() + diagnostics.advisories.len(), expected.len());
        }
    }
}
