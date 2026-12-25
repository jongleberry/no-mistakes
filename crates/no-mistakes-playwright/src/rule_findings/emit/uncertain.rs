use super::unique_rule;
use crate::analysis::types::{CoverageReport, DuplicateSelector};
use crate::rule_findings::UncertainValues;
use crate::schema::{PLAYWRIGHT_COVERAGE, PLAYWRIGHT_UNIQUE_HTML_IDS};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;

const REWRITE: &str =
    "a call, a computed key or a later write decides whether the element gets this value; use a literal or a constant";

/// A value without a locator that the element may never get.
pub(in crate::rule_findings) fn uncertain_coverage(
    diagnostics: &mut AnalysisDiagnostics,
    report: &CoverageReport,
    policy: Unanalyzable,
) {
    for selector in &report.selectors {
        if selector.uncertain && !selector.covered {
            let problem = if selector.possible_tests.is_empty() {
                "is not covered by a Playwright locator, but this is unanalyzable".to_string()
            } else {
                format!(
                    "has unconfirmed test selection for {}, and this is unanalyzable",
                    selector.possible_tests.join(", ")
                )
            };
            let finding = finding(
                PLAYWRIGHT_COVERAGE,
                &selector.file,
                selector.line,
                (&selector.attribute, &selector.value),
                &problem,
            );
            diagnostics.unanalyzable(policy, finding);
        }
    }
}

/// A value that repeats another only if the element really gets it.
pub(in crate::rule_findings) fn possible_duplicates(
    diagnostics: &mut AnalysisDiagnostics,
    possible: &[DuplicateSelector],
    unique_test_ids: bool,
    unique_html_ids: bool,
    policies: UncertainValues,
) {
    for selector in possible {
        let Some(rule) = unique_rule(selector, unique_test_ids, unique_html_ids) else {
            continue;
        };
        let policy = if rule == PLAYWRIGHT_UNIQUE_HTML_IDS {
            policies.unique_html_ids
        } else {
            policies.unique_test_ids
        };
        let finding = finding(
            rule,
            &selector.file,
            selector.line,
            (&selector.attribute, &selector.value),
            "may be duplicated, but this is unanalyzable",
        );
        diagnostics.unanalyzable(policy, finding);
    }
}

fn finding(
    rule: &str,
    file: &str,
    line: usize,
    (attribute, value): (&str, &str),
    problem: &str,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: rule.to_string(),
        file: file.to_string(),
        line,
        message: format!("selector [{attribute}=\"{value}\"] {problem}: {REWRITE}"),
        import: None,
        target: Some(format!("{attribute}={value}")),
    }
}

#[cfg(test)]
mod tests;
