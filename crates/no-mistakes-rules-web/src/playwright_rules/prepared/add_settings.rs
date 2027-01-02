use crate::playwright_rules::{selection::RuleSelection, test_flow};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::PlaywrightFactPlan;
use no_mistakes_core::codebase::check_outcome::CheckFailure;
use no_mistakes_core::playwright::analysis::discover::discover_test_files_from_visible;
use no_mistakes_core::playwright::fsutil::VisiblePathSnapshot;
use no_mistakes_core::playwright::{config, playwright_config};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct FlowDirectoryScope<'a> {
    pub(super) filters: Option<&'a test_flow::Filters>,
    pub(super) failures: &'a mut Vec<CheckFailure>,
}

pub(super) fn add_settings_facts(
    root: &Path,
    settings: &config::Settings,
    loaded_configs: &[(PathBuf, playwright_config::PlaywrightConfig)],
    snapshot: &VisiblePathSnapshot,
    fact_plan: &mut PlaywrightFactPlan,
    selection: &RuleSelection,
    flow: FlowDirectoryScope<'_>,
) -> Result<(
    Arc<Vec<no_mistakes_core::playwright::analysis::context::DiscoveredTestFile>>,
    Vec<String>,
)> {
    let playwright = playwright_config::select_loaded_for_rules(
        root,
        &settings.playwright_configs,
        settings.project.as_deref(),
        loaded_configs,
    );
    let playwright = playwright?;
    if let Some(filters) = flow.filters.filter(|_| settings.test_include.is_empty()) {
        report_missing_directories(root, &playwright, filters, flow.failures);
    }
    let app_analysis = selection.selects_existing_rules();
    let test_files = discover_test_files_from_visible(root, settings, &playwright, snapshot)?;
    if app_analysis {
        for test_file in &test_files {
            let attributes = test_file.test_id_attributes();
            fact_plan.add_file(
                no_mistakes_core::codebase::check_facts::PlaywrightFactSelection {
                    path: test_file.path.clone(),
                    navigation_helpers: &settings.navigation_helpers,
                    selector_wrappers: &settings.selector_wrappers,
                    selector_attributes: &settings.selector_attributes,
                    component_selector_attributes: &settings.component_selector_attributes,
                    html_ids: settings.html_ids,
                    test_id_attributes: &attributes,
                    policy: no_mistakes_core::playwright::playwright_tests::TestPolicy {
                        assert_conditional_tests: false,
                        allow_skipped_tests: false,
                    },
                    demands_text_imports: app_analysis,
                },
            );
        }
    }
    if app_analysis {
        fact_plan.add_source_settings(
            root,
            settings.clone(),
            selection.unique_html_ids,
            snapshot,
        )?;
    }
    let warnings = playwright.matcher_warnings(root);
    fact_plan.add_matcher_warnings(settings.project.clone(), warnings.clone());
    Ok((Arc::new(test_files), warnings))
}

fn report_missing_directories(
    root: &Path,
    playwright: &playwright_config::PlaywrightConfig,
    filters: &test_flow::Filters,
    failures: &mut Vec<CheckFailure>,
) {
    for project in &playwright.projects {
        let dir = project.test_dir(root);
        if !dir.is_dir()
            && filters
                .iter()
                .any(|scope| scope.filter.may_match_below(&dir))
        {
            failures.push(CheckFailure::new(
                test_flow::RULE_ID,
                format!(
                    "Playwright project `{}` has a missing test directory `{}`",
                    project.name.as_deref().unwrap_or("default"),
                    no_mistakes_core::playwright::fsutil::relative_string(root, &dir),
                ),
            ));
        }
    }
}
