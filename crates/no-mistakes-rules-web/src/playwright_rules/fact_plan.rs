use super::rule_selections;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::{PlaywrightFactPlan, PlaywrightFactSelection};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::playwright::analysis::discover::discover_test_files_from_visible;
use no_mistakes_core::playwright::fsutil::VisiblePathSnapshot;
use no_mistakes_core::playwright::{config, playwright_config, playwright_tests};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

pub use no_mistakes_core::playwright::rules::PlaywrightFactConsumers;

#[doc(hidden)]
pub fn fact_plan_for_consumers(
    root: &Path,
    _config_path: Option<&Path>,
    config: &NoMistakesConfig,
    consumers: PlaywrightFactConsumers,
    visible_paths: Option<&VisiblePathSnapshot>,
) -> Result<Option<PlaywrightFactPlan>> {
    // Selections need resolved frontend apps, which need a path snapshot.
    // Skip both when no Playwright rule or graph consumer will read the plan.
    if !super::configured(config) && !consumers.graph_selectors && !consumers.graph_routes {
        return Ok(None);
    }

    let owned_snapshot;
    let snapshot = match visible_paths {
        Some(snapshot) => snapshot,
        None => {
            // Same walk as `VisiblePathSnapshot::new` when diagnostics are off.
            owned_snapshot =
                VisiblePathSnapshot::new_observed(root, no_mistakes_core::diagnostics::current());
            &owned_snapshot
        }
    };
    let root_paths = snapshot.paths_for(root);
    let apps = no_mistakes_core::config::v2::frontend_apps(root, config, &root_paths)?;
    let selections = rule_selections(config, &apps)?;

    let mut prepared = selections
        .into_iter()
        .map(|selection| {
            let app_analysis = selection.selects_existing_rules();
            let settings = if app_analysis {
                config::settings_from_loaded_v2(
                    root,
                    config,
                    &[],
                    selection.playwright_project,
                    selection.app,
                    snapshot,
                )
            } else {
                config::settings_for_test_flow(root, config, selection.playwright_project, snapshot)
            };
            Ok((
                settings?,
                app_analysis,
                selection.unique_html_ids,
                selection.test_flow,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    if consumers.graph_selectors || consumers.graph_routes {
        prepared.push((
            {
                let settings =
                    config::settings_from_loaded_v2(root, config, &[], None, None, snapshot);
                settings?
            },
            consumers.graph_selectors,
            false,
            false,
        ));
    }

    let mut config_paths = prepared
        .iter()
        .flat_map(|(settings, _, _, _)| settings.playwright_configs.iter().cloned())
        .collect::<Vec<_>>();
    config_paths.sort();
    config_paths.dedup();
    let loaded_configs = playwright_config::load_configs_with_sources(
        root,
        &config_paths,
        Some(snapshot.source_store_for(root).as_ref()),
    );
    let loaded_configs = loaded_configs?;

    let mut plan = PlaywrightFactPlan::default();
    plan.skip_dynamic_recovery =
        super::effort::skip_dynamic_recovery(config, consumers.graph_selectors)?;
    let flow_scopes = super::test_flow::path_filters(root, config)?;
    let mut test_files_by_project = BTreeMap::new();
    for (settings, demands_text_imports, scan_html_ids, test_flow) in prepared {
        let playwright = playwright_config::select_loaded_for_rules(
            root,
            &settings.playwright_configs,
            settings.project.as_deref(),
            &loaded_configs,
        );
        let playwright = playwright?;
        let test_files = discover_test_files_from_visible(root, &settings, &playwright, snapshot)?;
        if demands_text_imports || consumers.graph_routes && !test_flow {
            for test_file in &test_files {
                let attributes = test_file.test_id_attributes();
                plan.add_file(PlaywrightFactSelection {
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
                    demands_text_imports,
                });
            }
        }
        if demands_text_imports || consumers.graph_routes {
            plan.add_source_settings(root, settings.clone(), scan_html_ids, snapshot)?;
        }
        if test_flow {
            super::test_flow::scope_tests(&flow_scopes, config, &settings, &test_files, &mut plan);
        }
        let test_files = Arc::new(test_files);
        plan.add_test_selection(
            &settings,
            Arc::clone(&test_files),
            playwright.matcher_warnings(root),
        );
        test_files_by_project.insert(settings.project.clone(), test_files);
    }
    plan.set_test_files_by_project(test_files_by_project.into_iter().collect());
    Ok(Some(plan))
}

#[cfg(test)]
mod tests;
