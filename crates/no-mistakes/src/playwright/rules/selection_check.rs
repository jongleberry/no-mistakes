use super::{
    config, effort, empty_roots, filter_rule_findings, playwright_tests, selection, unique_policy,
    PlaywrightCheckOutput,
};
use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::NoMistakesConfig;
use crate::playwright::analysis::pipeline::{
    analyze_selectors_with_policy_and_facts_from_snapshot,
    analyze_with_policy_and_facts_from_snapshot,
};
use anyhow::Result;
use std::path::Path;
pub(super) fn check_selection_with_facts(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    (snapshot, session): (
        &crate::playwright::fsutil::VisiblePathSnapshot,
        &crate::codebase::analysis_session::AnalysisSession,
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
    let analysis = if selection.coverage {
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
    let report = crate::playwright::rule_findings::findings_from_report_with_effort(
        &analysis,
        selection.unique_test_ids,
        selection.unique_html_ids,
        selection.prefer_test_id_locators,
        crate::playwright::rule_findings::CoverageFindingOptions {
            enabled: selection.coverage,
            routes: selection.cover_routes,
            selectors: selection.cover_selectors,
        },
        crate::playwright::rule_findings::LowEffortFindings {
            configured_html_id_selector: config::has_configured_html_id_selector(settings),
            unique_test_ids: unique_ids.low.then_some(unique_ids.unanalyzable),
            unique_html_ids: html_ids.low.then_some(html_ids.unanalyzable),
            coverage: coverage_effort.low.then_some(coverage_effort.unanalyzable),
            uncertain: crate::playwright::rule_findings::UncertainValues {
                unique_test_ids: unique_ids.unanalyzable,
                unique_html_ids: html_ids.unanalyzable,
                coverage: coverage_effort.unanalyzable,
            },
        },
    );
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
