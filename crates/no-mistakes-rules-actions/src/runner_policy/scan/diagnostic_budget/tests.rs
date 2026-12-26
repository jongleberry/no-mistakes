use super::*;

#[test]
fn retained_budget_preserves_prior_findings_across_jobs_and_channels() {
    let report = |line| finding("ci.yml", line, "job", "example diagnostic".into());
    let size = std::mem::size_of::<RuleFinding>()
        + report(1).file.len()
        + report(1).rule.len()
        + report(1).message.len()
        + report(1).target.unwrap().len();
    let mut budget = DiagnosticBudget {
        remaining: Some(size),
        ..DiagnosticBudget::default()
    };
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
    for policy in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        for drop_blocking in [true, false] {
            let mut budget = DiagnosticBudget {
                remaining: Some(0),
                ..DiagnosticBudget::default()
            };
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
            assert_eq!(
                expected.len(),
                usize::from(drop_blocking || !matches!(policy, Unanalyzable::Ignore))
            );
            assert!(expected.iter().all(|item| item.line == 0));
            assert_eq!(
                diagnostics.findings.len() + diagnostics.advisories.len(),
                expected.len()
            );
        }
    }
}

fn mock_suppressed(item: &RuleFinding, advisory: bool) -> SuppressedFinding {
    use no_mistakes_rule_kernel::suppression::{SuppressionDirective, SuppressionDirectiveKind};
    SuppressedFinding {
        domain: "filesystem".into(),
        rule: item.rule.clone(),
        file: item.file.clone(),
        source_file: item.file.clone(),
        line: Some(item.line),
        reason: item.message.clone(),
        directive: SuppressionDirective {
            kind: SuppressionDirectiveKind::NextLine,
            line: item.line.saturating_sub(1),
        },
        native_advisory: advisory,
    }
}

#[test]
fn byte_cap_drops_suppressed_candidates_without_a_false_overflow_blocker() {
    let suppress = |item: &RuleFinding, advisory: bool| Some(mock_suppressed(item, advisory));
    let mut budget = DiagnosticBudget::new(Some(&suppress), None);
    let candidate = finding(
        ".github/workflows/ci.yml",
        7,
        "build",
        "suppressed action".into(),
    );
    budget.remaining = Some(0);
    let mut diagnostics = AnalysisDiagnostics::default();
    diagnostics.findings.push(candidate);
    budget.retain_new(&mut diagnostics);
    assert!(diagnostics.findings.is_empty());
    assert_eq!(diagnostics.suppressed.len(), 1);
    budget.report_overflow(
        ".github/workflows/ci.yml",
        Unanalyzable::Ignore,
        &mut diagnostics,
    );
    assert!(diagnostics.findings.is_empty());
    assert!(diagnostics.advisories.is_empty());
}

#[test]
fn budget_charges_original_and_configured_text_for_retained_diagnostics() {
    let suppress = |_: &RuleFinding, _| None;
    let long = "diagnostic".repeat(256);
    for (original, configured) in [("short", long.as_str()), (long.as_str(), "short")] {
        let candidate = finding(".github/workflows/ci.yml", 12, "visible", original.into());
        let base_bytes = DiagnosticBudget::new(Some(&suppress), None).finding_bytes(&candidate)
            - candidate.message.len();
        let message_bytes = candidate.message.len() + configured.len() + 2;
        for (room, retained) in [(message_bytes - 1, false), (message_bytes, true)] {
            let mut budget = DiagnosticBudget::new(Some(&suppress), Some(configured));
            budget.remaining = Some(base_bytes + room);
            let mut diagnostics = AnalysisDiagnostics::default();
            diagnostics.findings.push(candidate.clone());
            budget.retain_new(&mut diagnostics);
            assert_eq!(!diagnostics.findings.is_empty(), retained);
            assert_eq!(budget.dropped_findings, !retained);
        }
    }
}

#[test]
fn suppressed_audit_overflow_preserves_directive_without_blocking() {
    let candidate = finding(
        ".github/workflows/ci.yml",
        7,
        "build",
        "suppressed action".into(),
    );
    let record = mock_suppressed(&candidate, false);
    let mut budget = DiagnosticBudget::new(None, None);
    budget.remaining_suppressed = 0;
    let mut diagnostics = AnalysisDiagnostics::default();
    diagnostics.suppressed.push(record);
    budget.retain_new(&mut diagnostics);
    assert_eq!(diagnostics.suppressed.len(), 1);
    assert!(diagnostics.suppressed[0]
        .reason
        .contains("detail budget was exhausted"));
    budget.report_overflow(
        ".github/workflows/ci.yml",
        Unanalyzable::Report,
        &mut diagnostics,
    );
    assert!(diagnostics.findings.is_empty());
}
