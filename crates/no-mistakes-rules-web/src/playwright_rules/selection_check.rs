use super::{
    effort, empty_roots, filter::filter_rule_findings, policy::unique_policy, selection,
    PlaywrightCheckOutput,
};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::playwright::analysis::pipeline::{
    analyze_selectors_with_policy_and_facts_from_snapshot,
    analyze_with_policy_and_facts_from_snapshot,
};
use no_mistakes_core::playwright::{config, playwright_tests};
use std::path::Path;
pub(super) fn check_selection_with_facts(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    (snapshot, session): (
        &no_mistakes_core::playwright::fsutil::VisiblePathSnapshot,
        &no_mistakes_core::codebase::analysis_session::AnalysisSession,
    ),
    selection: &selection::RuleSelection,
    settings: &config::Settings,
) -> Result<PlaywrightCheckOutput> {
    if !selection.selects_existing_rules() {
        return Ok(PlaywrightCheckOutput {
            findings: Vec::new(),
            advisories: Vec::new(),
        });
    }
    let test_policy = playwright_tests::TestPolicy {
        assert_conditional_tests: false,
        allow_skipped_tests: false,
    };
    let unique_ids = effort::unique_test_ids_policy(config)?;
    let html_ids = effort::unique_html_ids_policy(config)?;
    let coverage_effort = effort::coverage_policy(config)?;
    let unique_policy = unique_policy(
        selection.unique_test_ids,
        selection.unique_html_ids,
        unique_ids.low,
        html_ids.low,
    );
    let analysis = if selection.coverage && selection.cover_routes {
        analyze_with_policy_and_facts_from_snapshot(
            root,
            settings,
            test_policy,
            unique_policy,
            false,
            facts,
            (snapshot, session),
        )
    } else {
        analyze_selectors_with_policy_and_facts_from_snapshot(
            root,
            settings,
            test_policy,
            unique_policy,
            facts,
            (snapshot, session),
        )
    }?;
    let mut report = no_mistakes_playwright::rule_findings::findings_from_report_with_effort(
        &analysis,
        selection.unique_test_ids,
        selection.unique_html_ids,
        selection.prefer_test_id_locators,
        no_mistakes_playwright::rule_findings::CoverageFindingOptions {
            enabled: selection.coverage,
            routes: selection.cover_routes,
            selectors: selection.cover_selectors,
        },
        no_mistakes_playwright::rule_findings::LowEffortFindings {
            configured_html_id_selector: config::has_configured_html_id_selector(settings),
            unique_test_ids: unique_ids.low.then_some(unique_ids.unanalyzable),
            unique_html_ids: html_ids.low.then_some(html_ids.unanalyzable),
            coverage: coverage_effort.low.then_some(coverage_effort.unanalyzable),
            uncertain: no_mistakes_playwright::rule_findings::UncertainValues {
                unique_test_ids: unique_ids.unanalyzable,
                unique_html_ids: html_ids.unanalyzable,
                coverage: coverage_effort.unanalyzable,
            },
        },
    );
    if selection.cover_routes && selection.coverage {
        let diagnostics = uncertain_visits(root, facts, settings, coverage_effort.unanalyzable);
        report.findings.extend(diagnostics.findings);
        report.advisories.extend(diagnostics.advisories);
    }
    let mut advisories = filter_rule_findings(root, config, report.advisories)?;
    // On the config file, which the path filters of the rule do not select.
    advisories.extend(empty_roots::advisories(
        root, config, selection, settings, snapshot,
    ));
    Ok(PlaywrightCheckOutput {
        findings: filter_rule_findings(root, config, report.findings)?,
        advisories,
    })
}

fn uncertain_visits(
    root: &Path,
    facts: &CheckFactMap,
    settings: &config::Settings,
    policy: no_mistakes_core::config::v2::Unanalyzable,
) -> no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics {
    use no_mistakes_core::codebase::rules::RuleFinding;
    use no_mistakes_playwright::facts::paths::relative_string;
    use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

    let mut diagnostics = AnalysisDiagnostics::default();
    let Some((tests, _)) = facts.playwright_test_selection(settings) else {
        return diagnostics;
    };
    for test in tests.iter() {
        let Some(prepared) = facts.ts.get(&test.path).and_then(|f| f.playwright.as_ref()) else {
            continue;
        };
        for (line, name) in &prepared.uncertain_visits {
            let message = format!(
                "Navigation through `{name}` is unanalyzable. Use an unconditional visit with a literal URL on the supplied page and a stable receiver."
            );
            diagnostics.unanalyzable(
                policy,
                RuleFinding {
                    rule: super::PLAYWRIGHT_COVERAGE.into(),
                    file: relative_string(root, &test.path),
                    line: *line as usize,
                    target: Some(name.clone()),
                    message,
                    import: None,
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                },
            );
        }
    }
    diagnostics
}
