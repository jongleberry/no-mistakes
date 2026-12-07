use super::scan::{classify_suppression, scan_workflow_with_budget};
use super::{diagnostics_with_files_and_sources, RULE_ID};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_actions::runner_policy::{
    options::{compile, Options, RestrictedLabelPolicy},
    policy::RestrictedActionBudget,
    scan::finding,
};
use std::collections::BTreeMap;
use std::sync::Arc;

#[test]
fn restricted_action_budget_is_shared_across_aliased_jobs_and_preserves_findings() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("action-budget");
    let names = [
        "action-budget-step-suppression.yml",
        "action-budget-file-suppression.yml",
    ];
    let step_suppression_name = names[0];
    let paths = names.map(|name| root.join(".github/workflows").join(name));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: vec!["docker://".into()],
            },
        )]),
        ..Options::default()
    })
    .unwrap();

    for name in names {
        let rel = format!(".github/workflows/{name}");
        let scan = scan_workflow_with_budget(
            &root,
            &root.join(&rel),
            &rel,
            &sources,
            &opts,
            Unanalyzable::Report,
            RestrictedActionBudget::with_limits(usize::MAX, 1),
        );
        assert!(
            scan.unresolved_jobs.is_empty(),
            "known runner labels stay resolved: {name}"
        );
        let expected_actions = usize::from(name.contains("step-suppression"));
        let expected_overflow = usize::from(name.contains("step-suppression"));
        assert_eq!(
            scan.diagnostics
                .findings
                .iter()
                .filter(|f| f.line == 0 && f.target.as_deref() == Some("unanalyzable"))
                .count(),
            expected_overflow,
            "one workflow-scoped budget diagnostic: {name}"
        );
        assert_eq!(
            scan.diagnostics
                .findings
                .iter()
                .filter(|f| f.message.contains("uses disallowed action"))
                .count(),
            expected_actions,
            "findings before exhaustion are preserved: {name}"
        );
        assert_eq!(
            scan.diagnostics.suppressed.len(),
            2,
            "suppressed action records are retained: {name}"
        );
        let mut findings = scan.diagnostics.findings;
        no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources(
            &root,
            &mut findings,
            &sources,
        );
        if name.contains("step-suppression") {
            assert_eq!(findings.len(), 2);
            assert_eq!(findings.iter().filter(|f| f.line == 0).count(), 1);
        } else {
            assert!(findings.is_empty());
        }
    }

    let rel = format!(".github/workflows/{step_suppression_name}");
    for (policy, name) in [
        (Unanalyzable::Advise, "advise"),
        (Unanalyzable::Ignore, "ignore"),
    ] {
        let scan = scan_workflow_with_budget(
            &root,
            &root.join(&rel),
            &rel,
            &sources,
            &opts,
            policy,
            RestrictedActionBudget::with_limits(usize::MAX, 1),
        );
        assert_eq!(
            scan.diagnostics
                .findings
                .iter()
                .filter(|f| f.line == 0)
                .count(),
            1,
            "{name}"
        );
        assert!(scan.diagnostics.advisories.is_empty());
        assert!(scan.unresolved_jobs.is_empty());
        let mut findings = scan.diagnostics.findings;
        no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources(
            &root,
            &mut findings,
            &sources,
        );
        assert_eq!(findings.iter().filter(|f| f.line == 0).count(), 1, "{name}");
        assert_eq!(findings.len(), 2, "{name}");
    }
}

fn report_with_configured_message(
    fixture: &str,
    workflow: &str,
    message_bytes: usize,
) -> AnalysisDiagnostics {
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
        let report = report_with_configured_message(fixture, workflow, 1024 * 1024 + 1);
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

#[test]
fn suppression_classification_is_invoked_by_runner_scanner() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("action-budget");
    let rel = ".github/workflows/action-budget-step-suppression.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[path])));
    let candidate = finding(rel, 7, "build", "suppressed action".into());
    assert!(classify_suppression(&root, &sources, &candidate, false).is_some());
}
