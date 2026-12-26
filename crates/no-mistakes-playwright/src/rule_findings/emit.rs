use super::CoverageFindingOptions;
use crate::analysis::types::{Analysis, CoverageReport, DuplicateSelector, Edge};
use crate::schema::{
    PLAYWRIGHT_COVERAGE, PLAYWRIGHT_PREFER_TEST_ID_LOCATORS, PLAYWRIGHT_UNIQUE_HTML_IDS,
    PLAYWRIGHT_UNIQUE_TEST_IDS,
};
use crate::selectors::HTML_ID_ATTRIBUTE;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;

mod low_effort;
mod uncertain;

pub(super) use low_effort::{unanalyzable, unanalyzable_html_ids};
pub(super) use uncertain::{possible_duplicates, uncertain_coverage};

pub(super) fn coverage(
    report: &CoverageReport,
    options: CoverageFindingOptions,
    literal_selectors_only: bool,
    uncertainty: (&mut AnalysisDiagnostics, Unanalyzable),
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    if options.routes {
        for route in report.routes.iter().filter(|route| !route.covered) {
            let mut finding = RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: PLAYWRIGHT_COVERAGE.to_string(),
                file: route.file.clone(),
                line: 1,
                message: if route.possible_tests.is_empty() {
                    format!(
                        "Next.js route `{}` is not covered by a Playwright navigation assertion",
                        route.route
                    )
                } else {
                    unconfirmed_tests(format!("route `{}`", route.route), &route.possible_tests)
                },
                import: None,
                target: Some(route.route.clone()),
            };
            if crate::routes::intercepted(&route.file) {
                finding.message = crate::routes::interception_warning(&route.route);
                uncertainty.0.unanalyzable(uncertainty.1, finding);
            } else {
                findings.push(finding);
            }
        }
    }
    if !options.selectors {
        return findings;
    }
    for selector in report.selectors.iter().filter(|selector| {
        !selector.covered
            && !selector.unsupported_dynamic
            && !selector.uncertain
            && !(literal_selectors_only && !selector.literal_exact)
    }) {
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: PLAYWRIGHT_COVERAGE.to_string(),
            file: selector.file.clone(),
            line: selector.line.max(1),
            message: uncovered_selector_message(selector),
            import: None,
            target: Some(format!("{}={}", selector.attribute, selector.value)),
        });
    }
    findings
}

fn unconfirmed_tests(target: String, files: &[String]) -> String {
    format!(
        "Playwright coverage for {target} is uncertain because test selection could not be confirmed for {}",
        files.join(", ")
    )
}

fn uncovered_selector_message(selector: &crate::analysis::types::CoverageSelector) -> String {
    if !selector.possible_tests.is_empty() {
        return unconfirmed_tests(
            format!("selector [{}=\"{}\"]", selector.attribute, selector.value),
            &selector.possible_tests,
        );
    }
    let mut message = format!(
        "selector [{}=\"{}\"] is not covered by a Playwright locator",
        selector.attribute, selector.value
    );
    if let Some(reference) = selector.helper_references.first() {
        message.push_str(&format!(
            "; found '{}' in {}:{} {}, but selector coverage only counts literal getByTestId('{}') calls. Inline the getByTestId call or add explicit wrapper support.",
            selector.value, reference.test_file, reference.line, reference.call, selector.value
        ));
    }
    message
}

/// The enabled rule that owns a repeated value.
fn unique_rule(
    selector: &DuplicateSelector,
    unique_test_ids: bool,
    unique_html_ids: bool,
) -> Option<&'static str> {
    if selector.attribute == HTML_ID_ATTRIBUTE && unique_html_ids {
        return Some(PLAYWRIGHT_UNIQUE_HTML_IDS);
    }
    unique_test_ids.then_some(PLAYWRIGHT_UNIQUE_TEST_IDS)
}

pub(super) fn unique(
    duplicates: &[DuplicateSelector],
    unique_test_ids: bool,
    unique_html_ids: bool,
) -> Vec<RuleFinding> {
    duplicates
        .iter()
        .filter_map(|selector| {
            let rule = unique_rule(selector, unique_test_ids, unique_html_ids)?;
            Some(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: rule.to_string(),
                file: selector.file.clone(),
                line: selector.line,
                message: format!(
                    "selector [{}=\"{}\"] is duplicated{}; Playwright selectors must be unique",
                    selector.attribute,
                    selector.value,
                    other_copies(duplicates, selector)
                ),
                import: None,
                target: Some(format!("{}={}", selector.attribute, selector.value)),
            })
        })
        .collect()
}

/// ` at a.tsx:3 and 2 more places`. A test id can be a copy under another test id
/// attribute, but never of an HTML id.
fn other_copies(duplicates: &[DuplicateSelector], selector: &DuplicateSelector) -> String {
    let html_id = |selector: &DuplicateSelector| selector.attribute == HTML_ID_ATTRIBUTE;
    let mut others = duplicates.iter().filter(|other| {
        *other != selector && other.value == selector.value && html_id(other) == html_id(selector)
    });
    let Some(first) = others.next() else {
        return String::new();
    };
    let more = match others.count() {
        0 => String::new(),
        1 => " and 1 more place".to_owned(),
        count => format!(" and {count} more places"),
    };
    format!(" at {}:{}{more}", first.file, first.line)
}

pub(super) fn prefer_test_id_locators(analysis: &Analysis) -> Vec<RuleFinding> {
    let mut by_locator = BTreeMap::new();
    for edge in &analysis.edges.edges {
        let Edge::LocatorText {
            test_file,
            locator_kind,
            locator,
            test_id_attributes,
            selector_refs,
            line,
            ..
        } = edge
        else {
            continue;
        };
        let Some(selector) = selector_refs
            .iter()
            .find(|selector| test_id_attributes.contains(&selector.attribute))
        else {
            continue;
        };
        by_locator
            .entry((test_file.as_ref().clone(), *line as usize, locator.clone()))
            .or_insert_with(|| {
                RuleFinding { causes: Vec::new(),
                    rule: PLAYWRIGHT_PREFER_TEST_ID_LOCATORS.to_string(),
                    file: test_file.as_ref().clone(),
                    line: *line as usize,
                    message: format!(
                        "Prefer getByTestId('{}') over copy-coupled {} locator {}; matched app element exposes {}=\"{}\"",
                        selector.value, locator_kind, locator, selector.attribute, selector.value
                    ),
                    import: None,
                    target: Some(format!("{}={}", selector.attribute, selector.value)), uncovered_lines: Vec::new()
                }
            });
    }
    by_locator.into_values().collect()
}
