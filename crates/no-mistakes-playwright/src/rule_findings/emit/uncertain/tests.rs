use super::REWRITE;
use crate::analysis::types::{CoverageReport, CoverageSelector, DuplicateSelector, Summary};
use crate::rule_findings::tests::analysis;
use crate::rule_findings::{
    findings_from_report_with_effort, CoverageFindingOptions, LowEffortFindings, UncertainValues,
};
use crate::schema::{PLAYWRIGHT_COVERAGE, PLAYWRIGHT_UNIQUE_HTML_IDS, PLAYWRIGHT_UNIQUE_TEST_IDS};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;

fn selector(value: &str, covered: bool, uncertain: bool) -> CoverageSelector {
    CoverageSelector {
        possible_tests: vec![],
        attribute: "data-testid".to_string(),
        value: value.to_string(),
        file: "web/app/row.tsx".to_string(),
        covered,
        unsupported_dynamic: false,
        tests: vec![],
        tests_detail: vec![],
        selectors: vec![],
        helper_references: vec![],
        line: 3,
        literal_exact: false,
        uncertain,
    }
}

fn duplicate(attribute: &str) -> DuplicateSelector {
    DuplicateSelector {
        attribute: attribute.to_string(),
        value: "row-empty".to_string(),
        file: "web/app/row.tsx".to_string(),
        line: 3,
    }
}

fn report() -> CoverageReport {
    CoverageReport {
        warnings: vec![],
        browser_setting_warnings: vec![],
        summary: Summary {
            total_routes: 0,
            covered_routes: 0,
            uncovered_routes: 0,
            total_selectors: 3,
            covered_selectors: 1,
            uncovered_selectors: 2,
            duplicate_selectors: 0,
            total_fetch_apis: 0,
            covered_fetch_apis: 0,
            uncovered_fetch_apis: 0,
        },
        routes: vec![],
        selectors: vec![
            selector("row-sure", false, false),
            selector("row-empty", false, true),
            selector("row-tested", true, true),
        ],
        duplicate_selectors: vec![],
        possible_duplicate_selectors: vec![duplicate("data-testid"), duplicate("id")],
        fetch_apis: vec![],
    }
}

fn coverage_rule(enabled: bool) -> CoverageFindingOptions {
    CoverageFindingOptions {
        enabled,
        routes: true,
        selectors: true,
    }
}

fn rows(findings: &[RuleFinding]) -> Vec<(&str, &str)> {
    findings
        .iter()
        .map(|finding| (finding.rule.as_str(), finding.target.as_deref().unwrap()))
        .collect()
}

#[test]
fn an_uncertain_value_follows_the_policy_of_its_own_rule() {
    let outcome = findings_from_report_with_effort(
        &analysis(report(), vec![]),
        true,
        true,
        false,
        coverage_rule(true),
        LowEffortFindings {
            uncertain: UncertainValues {
                unique_test_ids: Unanalyzable::Advise,
                unique_html_ids: Unanalyzable::Ignore,
                coverage: Unanalyzable::Report,
            },
            ..LowEffortFindings::default()
        },
    );
    assert_eq!(
        rows(&outcome.findings),
        [
            (PLAYWRIGHT_COVERAGE, "data-testid=row-empty"),
            (PLAYWRIGHT_COVERAGE, "data-testid=row-sure"),
        ]
    );
    let says = |index: usize| outcome.findings[index].message.ends_with(REWRITE);
    assert!(says(0) && !says(1));
    assert_eq!(
        rows(&outcome.advisories),
        [(PLAYWRIGHT_UNIQUE_TEST_IDS, "data-testid=row-empty")]
    );
}

#[test]
fn only_an_enabled_rule_reports_uncertain_values() {
    let run = |test_ids, html_ids| {
        let analysis = analysis(report(), vec![]);
        let low = LowEffortFindings::default();
        let coverage = coverage_rule(false);
        findings_from_report_with_effort(&analysis, test_ids, html_ids, false, coverage, low)
            .findings
    };
    assert_eq!(
        rows(&run(false, true)),
        [(PLAYWRIGHT_UNIQUE_HTML_IDS, "id=row-empty")]
    );
    assert!(run(false, false).is_empty());
}

#[test]
fn uncertain_coverage_names_possible_tests_and_keeps_reason() {
    let make_report = || {
        let mut with_possible = selector("row-maybe", false, true);
        with_possible.possible_tests = vec![
            "tests/e2e/row.spec.ts".to_string(),
            "tests/e2e/other.spec.ts".to_string(),
        ];
        let mut report = report();
        report.selectors = vec![with_possible];
        report.possible_duplicate_selectors.clear();
        report
    };

    let run = |policy| {
        findings_from_report_with_effort(
            &analysis(make_report(), vec![]),
            false,
            false,
            false,
            coverage_rule(true),
            LowEffortFindings {
                uncertain: UncertainValues {
                    coverage: policy,
                    ..UncertainValues::default()
                },
                ..LowEffortFindings::default()
            },
        )
    };

    let reported = run(Unanalyzable::Report);
    assert_eq!(reported.findings.len(), 1);
    let message = &reported.findings[0].message;
    assert!(
        message.contains("tests/e2e/row.spec.ts, tests/e2e/other.spec.ts"),
        "{message}"
    );
    assert!(
        !message.contains("is not covered by a Playwright locator"),
        "{message}"
    );
    assert!(message.ends_with(REWRITE), "{message}");

    let advised = run(Unanalyzable::Advise);
    assert!(advised.findings.is_empty());
    assert_eq!(advised.advisories.len(), 1);

    let ignored = run(Unanalyzable::Ignore);
    assert!(ignored.findings.is_empty());
    assert!(ignored.advisories.is_empty());
}
