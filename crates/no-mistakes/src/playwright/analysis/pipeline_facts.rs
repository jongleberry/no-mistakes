use super::types::UniqueSelectorPolicy;
use crate::playwright::config;
use crate::playwright::fsutil::VisiblePathSnapshot;
use crate::playwright::playwright_tests;
use anyhow::Result;
use std::path::Path;

pub(crate) fn standalone_facts(
    root: &Path,
    settings: &config::Settings,
    unique_selector_policy: UniqueSelectorPolicy,
    snapshot: &VisiblePathSnapshot,
) -> Result<crate::codebase::check_facts::CheckFactMap> {
    let mut fact_plan = standalone_fact_plan(root, settings, unique_selector_policy, snapshot)?;
    let paths = snapshot.paths_for(root);
    let sources = snapshot.source_store_for(root);
    let workspace =
        crate::codebase::package_analysis::load_indexed_from_source_store(root, &sources)
            .unwrap_or_default();
    fact_plan.configure_report_resolution(root, snapshot, std::sync::Arc::new(workspace), None);
    let mut files = paths
        .iter()
        .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
        .cloned()
        .collect::<Vec<_>>();
    files.extend(fact_plan.paths().cloned());
    files.sort();
    files.dedup();
    Ok(
        crate::codebase::check_facts::collect_check_facts_with_playwright(
            root,
            files,
            crate::codebase::check_facts::CheckFactPlan::default(),
            Some(fact_plan),
        ),
    )
}

pub fn standalone_fact_plan(
    root: &Path,
    settings: &config::Settings,
    unique_selector_policy: UniqueSelectorPolicy,
    snapshot: &VisiblePathSnapshot,
) -> Result<crate::codebase::check_facts::PlaywrightFactPlan> {
    let mut fact_plan = crate::codebase::check_facts::PlaywrightFactPlan::default();
    let extended = extend_standalone_fact_plan(
        &mut fact_plan,
        root,
        settings,
        unique_selector_policy,
        snapshot,
    );
    extended?;
    Ok(fact_plan)
}

pub(crate) fn extend_standalone_fact_plan(
    fact_plan: &mut crate::codebase::check_facts::PlaywrightFactPlan,
    root: &Path,
    settings: &config::Settings,
    unique_selector_policy: UniqueSelectorPolicy,
    snapshot: &VisiblePathSnapshot,
) -> Result<()> {
    let playwright = crate::playwright::playwright_config::load_many_with_sources(
        root,
        &settings.playwright_configs,
        settings.project.as_deref(),
        Some(snapshot.source_store_for(root).as_ref()),
    );
    let playwright = playwright?;
    extend_fact_plan_with_config(
        fact_plan,
        root,
        settings,
        unique_selector_policy,
        snapshot,
        &playwright,
        &[],
    )
}

pub(crate) fn extend_fact_plan_with_config(
    fact_plan: &mut crate::codebase::check_facts::PlaywrightFactPlan,
    root: &Path,
    settings: &config::Settings,
    unique_selector_policy: UniqueSelectorPolicy,
    snapshot: &VisiblePathSnapshot,
    playwright: &crate::playwright::playwright_config::PlaywrightConfig,
    planned_specs: &[(std::path::PathBuf, String)],
) -> Result<()> {
    let warnings = playwright.matcher_warnings(root);
    fact_plan.add_matcher_warnings(settings.project.clone(), warnings.clone());
    let test_files = crate::playwright::analysis::discover::discover_test_files_from_visible(
        root, settings, playwright, snapshot,
    );
    let mut test_files = test_files?;
    if !planned_specs.is_empty() {
        add_planned_specs(
            root,
            settings,
            snapshot,
            playwright,
            planned_specs,
            &mut test_files,
        )?;
    }
    for test_file in &test_files {
        let attributes = test_file.test_id_attributes();
        fact_plan.add_file(crate::codebase::check_facts::PlaywrightFactSelection {
            path: test_file.path.clone(),
            navigation_helpers: &settings.navigation_helpers,
            selector_wrappers: &settings.selector_wrappers,
            selector_attributes: &settings.selector_attributes,
            component_selector_attributes: &settings.component_selector_attributes,
            html_ids: settings.html_ids,
            test_id_attributes: &attributes,
            policy: playwright_tests::TestPolicy {
                assert_conditional_tests: false,
                allow_skipped_tests: false,
            },
            demands_text_imports: true,
        });
    }
    let test_files = std::sync::Arc::new(test_files);
    fact_plan.add_test_selection(settings, std::sync::Arc::clone(&test_files), warnings);
    fact_plan.add_test_files_for_project(settings.project.clone(), test_files);
    let added = fact_plan.add_source_settings(
        root,
        settings.clone(),
        unique_selector_policy.html_ids && !settings.html_ids,
        snapshot,
    );
    added?;
    Ok(())
}

fn add_planned_specs(
    root: &Path,
    settings: &config::Settings,
    snapshot: &VisiblePathSnapshot,
    playwright: &crate::playwright::playwright_config::PlaywrightConfig,
    planned: &[(std::path::PathBuf, String)],
    files: &mut Vec<super::context::DiscoveredTestFile>,
) -> Result<()> {
    use crate::playwright::fsutil::{build_config_globset, relative_string};
    use std::collections::BTreeMap;

    let exclude = build_config_globset(&settings.test_exclude)?;
    let mut extra = BTreeMap::new();
    for (path, name) in planned {
        if snapshot.classification_for(root, path).is_none()
            || exclude.is_match(relative_string(root, path))
            || !crate::playwright::selectors::is_source_file(path)
        {
            continue;
        }
        for project in &playwright.projects {
            if project.name.as_ref() == Some(name) {
                let context = super::context::test_project_context(
                    project,
                    settings.test_id_attribute_override.as_deref(),
                    &settings.selector_attributes,
                );
                extra.entry(path).or_insert_with(Vec::new).push(context);
            }
        }
    }
    // Keep uncertain runner matches separate from confirmed project settings.
    for file in files.iter_mut() {
        if !file.contexts.iter().any(|c| c.uncertain) {
            if let Some(contexts) = extra.remove(&file.path) {
                file.contexts.extend(contexts);
                file.contexts.sort();
                file.contexts.dedup();
            }
        }
    }
    for (path, mut contexts) in extra {
        contexts.sort();
        contexts.dedup();
        files.push(super::context::DiscoveredTestFile {
            path: path.clone(),
            contexts,
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(())
}
