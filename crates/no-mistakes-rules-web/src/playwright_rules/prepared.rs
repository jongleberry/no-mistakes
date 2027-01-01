use super::selection::rule_selections;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::PlaywrightFactPlan;
use no_mistakes_core::codebase::check_outcome::Prerequisite;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::playwright::config;
use no_mistakes_core::playwright::fsutil::VisiblePathSnapshot;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
type SettingsForProject<'a> = dyn FnMut(Option<String>, Option<String>, &VisiblePathSnapshot) -> Result<config::Settings>
    + 'a;

pub(super) use no_mistakes_core::playwright::rules::PreparedPlaywrightRules;

pub(super) struct PreparedState {
    pub(super) snapshot: Arc<VisiblePathSnapshot>,
    pub(super) selections: Vec<PreparedRuleSelection>,
    pub(super) analysis_gaps: AnalysisGaps,
}

pub(super) fn downcast_state(prepared: &PreparedPlaywrightRules) -> Option<&PreparedState> {
    prepared.state().downcast_ref::<PreparedState>()
}

pub(super) struct PreparedRuleSelection {
    pub(super) selection: super::selection::RuleSelection,
    pub(super) settings: Prerequisite<config::Settings>,
}

pub(super) fn prepare_with_settings(
    root: &Path,
    config: &NoMistakesConfig,
    snapshot: Arc<VisiblePathSnapshot>,
    _tsconfig: Arc<no_mistakes_core::codebase::ts_resolver::TsConfig>,
    workspace: Arc<no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap>,
    options: PreparationOptions,
    settings_for_project: &mut SettingsForProject<'_>,
) -> Result<Option<PreparedPlaywrightRules>> {
    let root_paths = snapshot.paths_for(root);
    let apps = no_mistakes_core::config::v2::frontend_apps(root, config, &root_paths)?;
    let selections = rule_selections(config, &apps)?;
    if selections.is_empty() {
        return Ok(None);
    }
    let mut failures = Vec::new();
    let mut analysis_gaps = BTreeMap::new();
    let flow_scopes = super::test_flow::path_filters(root, config)?;
    let mut prepared_settings = Vec::new();
    let mut prepared_selections = Vec::new();
    for selection in selections {
        let project = selection.playwright_project.clone();
        let settings = if selection.selects_existing_rules() {
            settings_for_project(project, selection.app.clone(), &snapshot)
        } else {
            config::settings_for_test_flow(root, config, project, &snapshot)
        };
        match settings {
            Ok(settings) => {
                prepared_settings.push((selection, partial::normalize_settings(root, settings)));
            }
            Err(error) if options.partial => {
                let failed = partial::selection_failures(&selection, None, &error);
                failures.extend(failed.clone());
                prepared_selections.push(PreparedRuleSelection {
                    selection,
                    settings: Prerequisite::Failed(failed),
                });
            }
            Err(error) => return Err(error),
        }
    }
    let mut config_paths = prepared_settings
        .iter()
        .flat_map(|(_, settings)| settings.playwright_configs.iter().cloned())
        .collect::<Vec<_>>();
    config_paths.sort();
    config_paths.dedup();
    let (loaded_configs, config_failures) =
        partial::load_configs(root, &config_paths, &snapshot, options.partial)?;
    let mut warnings = Vec::new();
    let mut fact_plan = PlaywrightFactPlan::default();
    fact_plan.skip_dynamic_recovery = super::effort::skip_dynamic_recovery(config, false)?;
    let mut test_files_by_project = BTreeMap::new();
    for (mut selection, mut settings) in prepared_settings {
        let mut failed = Vec::new();
        let ready = config_failures.is_empty()
            || partial::apply_failures(
                &selection,
                &mut settings,
                &loaded_configs,
                &config_failures,
                &mut failed,
            );
        if ready && !failed.is_empty() {
            partial::retain_known_checks(&mut selection, &mut failed);
        }
        if !failed.is_empty() {
            record_config_gaps(
                root,
                &root_paths,
                &settings,
                &failed,
                flow_scopes.get(&settings.project).map(Vec::as_slice),
                &mut analysis_gaps,
            );
            failures.extend(failed.iter().cloned());
        }
        if !ready {
            prepared_selections.push(PreparedRuleSelection {
                selection,
                settings: Prerequisite::Failed(failed),
            });
            continue;
        }
        let test_files = add_settings_facts(
            root,
            &settings,
            &loaded_configs,
            snapshot.as_ref(),
            &mut fact_plan,
            &selection,
            add_settings::FlowDirectoryScope {
                filters: flow_scopes.get(&settings.project).map(Vec::as_slice),
                failures: &mut failures,
            },
        );
        let (test_files, project_warnings) = match test_files {
            Ok(value) => value,
            Err(error) if options.partial => {
                let failed = partial::selection_failures(&selection, None, &error);
                failures.extend(failed.clone());
                prepared_selections.push(PreparedRuleSelection {
                    selection,
                    settings: Prerequisite::Failed(failed),
                });
                continue;
            }
            Err(error) => return Err(error),
        };
        warnings.extend(project_warnings.iter().cloned());
        fact_plan.add_test_selection(&settings, Arc::clone(&test_files), project_warnings);
        if selection.test_flow {
            super::test_flow::scope_tests(
                &flow_scopes,
                config,
                &settings,
                &test_files,
                &mut fact_plan,
            );
        }
        test_files_by_project.insert(settings.project.clone(), test_files);
        prepared_selections.push(PreparedRuleSelection {
            selection,
            settings: Prerequisite::Ready(settings),
        });
    }
    analysis_gaps::exclude_checked_flows(&mut analysis_gaps, &fact_plan);
    warnings.sort();
    warnings.dedup();
    fact_plan.set_matcher_warnings(warnings.clone());
    fact_plan.set_test_files_by_project(test_files_by_project.into_iter().collect());
    fact_plan.configure_report_resolution(root, &snapshot, workspace, options.tsconfig_catalog);
    Ok(Some(PreparedPlaywrightRules::from_parts(
        fact_plan,
        warnings,
        failures,
        Box::new(PreparedState {
            snapshot,
            selections: prepared_selections,
            analysis_gaps,
        }),
    )))
}
mod add_settings;
mod analysis_gaps;
use add_settings::add_settings_facts;
pub(in crate::playwright_rules) use analysis_gaps::{
    record_check_failures, record_execution_analysis_gaps,
};
use analysis_gaps::{record_config_gaps, AnalysisGaps};
mod partial;
#[cfg(test)]
mod tests;
pub(super) use partial::PreparationOptions;
