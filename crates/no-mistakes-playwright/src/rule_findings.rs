use crate::analysis::types::Analysis;
use crate::schema::{PLAYWRIGHT_COVERAGE, PLAYWRIGHT_UNIQUE_TEST_IDS};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;

mod emit;

#[derive(Clone, Copy)]
pub struct CoverageFindingOptions {
    pub enabled: bool,
    pub routes: bool,
    pub selectors: bool,
}

/// `options.unanalyzable` of each rule.
#[derive(Clone, Copy, Default)]
pub struct UncertainValues {
    pub unique_test_ids: Unanalyzable,
    pub unique_html_ids: Unanalyzable,
    pub coverage: Unanalyzable,
}

#[derive(Clone, Copy, Default)]
pub struct LowEffortFindings {
    pub unique_test_ids: Option<Unanalyzable>,
    pub unique_html_ids: Option<Unanalyzable>,
    pub coverage: Option<Unanalyzable>,
    /// What to do at max effort with a value that an element may never get.
    pub uncertain: UncertainValues,
    /// HTML IDs collected only for coverage are not configured test-ID hooks.
    pub configured_html_id_selector: bool,
}

pub struct ReportOutcome {
    pub findings: Vec<RuleFinding>,
    pub advisories: Vec<RuleFinding>,
}

pub fn findings_from_report_with_effort(
    analysis: &Analysis,
    unique_test_ids: bool,
    unique_html_ids: bool,
    prefer_test_id_locators: bool,
    coverage: CoverageFindingOptions,
    low: LowEffortFindings,
) -> ReportOutcome {
    let mut findings = Vec::new();
    let mut diagnostics = AnalysisDiagnostics::default();
    let report = &analysis.coverage;
    if coverage.enabled {
        findings.extend(emit::coverage(
            report,
            coverage,
            low.coverage.is_some(),
            (
                &mut diagnostics,
                low.coverage.unwrap_or(low.uncertain.coverage),
            ),
        ));
    }
    if unique_test_ids || unique_html_ids {
        findings.extend(emit::unique(
            &report.duplicate_selectors,
            unique_test_ids,
            unique_html_ids,
        ));
        emit::possible_duplicates(
            &mut diagnostics,
            &report.possible_duplicate_selectors,
            unique_test_ids,
            unique_html_ids,
            low.uncertain,
        );
    }
    if unique_test_ids {
        emit::unanalyzable(
            &mut diagnostics,
            report,
            PLAYWRIGHT_UNIQUE_TEST_IDS,
            low.unique_test_ids,
            unique_html_ids || !low.configured_html_id_selector,
        );
    }
    if unique_html_ids {
        emit::unanalyzable_html_ids(
            &mut diagnostics,
            &analysis.unanalyzable_html_ids,
            low.unique_html_ids,
        );
    }
    if coverage.enabled && coverage.selectors {
        if low.coverage.is_none() {
            emit::uncertain_coverage(&mut diagnostics, report, low.uncertain.coverage);
        }
        emit::unanalyzable(
            &mut diagnostics,
            report,
            PLAYWRIGHT_COVERAGE,
            low.coverage,
            false,
        );
    }
    if prefer_test_id_locators {
        findings.extend(emit::prefer_test_id_locators(analysis));
    }
    findings.extend(diagnostics.findings);
    findings.sort();
    findings.dedup();
    diagnostics.advisories.sort();
    diagnostics.advisories.dedup();
    ReportOutcome {
        findings,
        advisories: diagnostics.advisories,
    }
}

#[cfg(test)]
mod tests;
