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

#[test]
fn byte_cap_drops_suppressed_candidates_without_a_false_overflow_blocker() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root =
        crate::test_support::rule_fixture_root(super::super::super::RULE_ID).join("action-budget");
    let rel = ".github/workflows/action-budget-step-suppression.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[path])));
    let mut budget = DiagnosticBudget::new(&root, &sources, None);
    let candidate = finding(rel, 7, "build", "suppressed action".into());
    budget.remaining = Some(0);
    let mut diagnostics = AnalysisDiagnostics::default();
    diagnostics.findings.push(candidate);
    budget.retain_new(&mut diagnostics);
    assert!(diagnostics.findings.is_empty());
    assert_eq!(diagnostics.suppressed.len(), 1);
    budget.report_overflow(rel, Unanalyzable::Ignore, &mut diagnostics);
    assert!(diagnostics.findings.is_empty());
    assert!(diagnostics.advisories.is_empty());
}

#[test]
fn budget_charges_original_and_configured_text_for_retained_diagnostics() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root =
        crate::test_support::rule_fixture_root(super::super::super::RULE_ID).join("action-budget");
    let rel = ".github/workflows/action-budget-step-suppression.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[path])));
    let long = "diagnostic".repeat(256);
    for (original, configured) in [("short", long.as_str()), (long.as_str(), "short")] {
        let candidate = finding(rel, 12, "visible", original.into());
        let base_bytes = DiagnosticBudget::new(&root, &sources, None).finding_bytes(&candidate)
            - candidate.message.len();
        let message_bytes = candidate.message.len().max(configured.len());
        for (room, retained) in [(message_bytes - 1, false), (message_bytes, true)] {
            let mut budget = DiagnosticBudget::new(&root, &sources, Some(configured));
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
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root =
        crate::test_support::rule_fixture_root(super::super::super::RULE_ID).join("action-budget");
    let rel = ".github/workflows/action-budget-step-suppression.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[path])));
    let candidate = finding(rel, 7, "build", "suppressed action".into());
    let record = super::super::classify_suppression(&root, &sources, &candidate, false).unwrap();
    let mut budget = DiagnosticBudget::new(&root, &sources, None);
    budget.remaining_suppressed = 0;
    let mut diagnostics = AnalysisDiagnostics::default();
    diagnostics.suppressed.push(record);
    budget.retain_new(&mut diagnostics);
    assert_eq!(diagnostics.suppressed.len(), 1);
    assert!(
        diagnostics.suppressed[0]
            .reason
            .contains("detail budget was exhausted")
    );
    budget.report_overflow(rel, Unanalyzable::Report, &mut diagnostics);
    assert!(diagnostics.findings.is_empty());
}

fn report_with_configured_message(
    fixture: &str,
    workflow: &str,
    message_bytes: usize,
) -> AnalysisDiagnostics {
    use crate::codebase::rules::github_actions_runner_policy::{
        RULE_ID, diagnostics_with_files_and_sources,
    };
    use crate::codebase::ts_source::FileInventory;
    use crate::config::v2::NoMistakesConfig;
    use std::sync::Arc;

    let fixtures = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(fixtures.join("control-text/config.yml")).unwrap();
    let mut config: NoMistakesConfig = serde_yaml::from_str(&source).unwrap();
    config.rules[0].message = Some("x".repeat(message_bytes));
    let root = fixtures.join(fixture);
    let files = [root.join(".github/workflows").join(workflow)];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap()
}

#[test]
fn suppressed_diagnostic_leaves_budget_for_visible_finding() {
    let report = report_with_configured_message("diagnostic-budget", "ci.yml", 600 * 1024);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].line, 5);
    assert_eq!(report.findings[0].target.as_deref(), Some("visible"));
    assert_eq!(report.suppressed.len(), 1);
    assert_eq!(report.suppressed[0].line, Some(3));
}

#[test]
fn oversized_configured_message_keeps_the_overflow_marker_bounded() {
    for (fixture, workflow) in [
        ("control-text", "ci.yml"),
        ("scan-edges", "broken.yml"),
        ("scan-edges", "sequence.yml"),
        ("scan-edges", "missing-jobs.yml"),
        ("scan-edges", "scalar-jobs.yml"),
    ] {
        let report =
            report_with_configured_message(fixture, workflow, MAX_WORKFLOW_DIAGNOSTIC_BYTES + 1);
        assert_eq!(report.findings.len(), 1, "{workflow}");
        let finding = &report.findings[0];
        assert_eq!(finding.line, 0, "{workflow}");
        assert!(
            finding.message.contains("workflow diagnostic size limit"),
            "{workflow}"
        );
        assert!(finding.message.len() < 256, "{workflow}");
    }
}
