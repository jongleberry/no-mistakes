use super::prepared::{prepare_with_settings, PreparationOptions, PreparedPlaywrightRules};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::PlaywrightFactPlan;
use no_mistakes_core::codebase::check_outcome::Prerequisite;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::playwright::config;
use no_mistakes_core::playwright::fsutil::VisiblePathSnapshot;
use std::path::Path;
use std::sync::Arc;

pub fn prepare(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
) -> Result<Option<PreparedPlaywrightRules>> {
    let snapshot = Arc::new(VisiblePathSnapshot::new(root));
    let paths = snapshot.paths_for(root);
    let sources = snapshot.source_store_for(root);
    let tsconfig =
        no_mistakes_core::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
            None, root, &paths, &sources,
        );
    let tsconfig = tsconfig?;
    let workspace = no_mistakes_core::codebase::package_analysis::load_indexed_from_source_store(
        root, &sources,
    )
    .unwrap_or_default();
    prepare_with_settings(
        root,
        config,
        snapshot,
        Arc::new(tsconfig),
        Arc::new(workspace),
        PreparationOptions::default(),
        &mut |project, app, snapshot| {
            config::load_settings_from_visible(root, config_path, &[], project, app, snapshot)
        },
    )
}

/// Prepare Playwright rule facts from the invocation's canonical candidates.
#[doc(hidden)]
pub fn prepare_from_snapshot(
    root: &Path,
    _config_path: Option<&Path>,
    config: &NoMistakesConfig,
    snapshot: Arc<VisiblePathSnapshot>,
    tsconfig: Arc<no_mistakes_core::codebase::ts_resolver::TsConfig>,
) -> Result<Option<PreparedPlaywrightRules>> {
    let workspace = Arc::new(
        no_mistakes_core::codebase::package_analysis::load_indexed_from_source_store(
            root,
            &snapshot.source_store_for(root),
        )
        .unwrap_or_default(),
    );
    prepare_with_settings(
        root,
        config,
        snapshot,
        tsconfig,
        workspace,
        PreparationOptions::default(),
        &mut |project, app, snapshot| {
            config::settings_from_loaded_v2(root, config, &[], project, app, snapshot)
        },
    )
}

/// Prepare aggregate Playwright facts while resolving imported wrapper modules
/// with the tsconfig selected for each importing package.
#[doc(hidden)]
pub fn prepare_from_snapshot_with_catalog(
    root: &Path,
    _config_path: Option<&Path>,
    config: &NoMistakesConfig,
    snapshot: Arc<VisiblePathSnapshot>,
    tsconfig: Arc<no_mistakes_core::codebase::ts_resolver::TsConfig>,
    tsconfig_catalog: Arc<no_mistakes_core::codebase::ts_resolver::TsConfigCatalog>,
    workspace: Arc<no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap>,
) -> Result<Option<PreparedPlaywrightRules>> {
    prepare_with_settings(
        root,
        config,
        snapshot,
        tsconfig,
        workspace,
        PreparationOptions {
            tsconfig_catalog: Some(tsconfig_catalog),
            partial: false,
        },
        &mut |project, app, snapshot| {
            config::settings_from_loaded_v2(root, config, &[], project, app, snapshot)
        },
    )
}

pub fn prepare_from_snapshot_with_catalog_partial(
    root: &Path,
    _config_path: Option<&Path>,
    config: &NoMistakesConfig,
    snapshot: Arc<VisiblePathSnapshot>,
    tsconfig: Arc<no_mistakes_core::codebase::ts_resolver::TsConfig>,
    tsconfig_catalog: Arc<no_mistakes_core::codebase::ts_resolver::TsConfigCatalog>,
    workspace: Arc<no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap>,
) -> Result<Option<PreparedPlaywrightRules>> {
    prepare_with_settings(
        root,
        config,
        snapshot,
        tsconfig,
        workspace,
        PreparationOptions {
            tsconfig_catalog: Some(tsconfig_catalog),
            partial: true,
        },
        &mut |project, app, snapshot| {
            config::settings_from_loaded_v2(root, config, &[], project, app, snapshot)
        },
    )
}

pub fn fact_plan(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
) -> Result<Option<PlaywrightFactPlan>> {
    Ok(prepare(root, config_path, config)?.map(|prepared| prepared.fact_plan()))
}

/// An omitted app filter must reuse the prepared project selection.
pub(super) fn report_view(
    prepared: &PreparedPlaywrightRules,
    project: Option<&str>,
    app: Option<&str>,
    scan_html_ids: bool,
) -> Option<(config::Settings, PlaywrightFactPlan)> {
    let state = super::prepared::downcast_state(prepared)?;
    let settings = state.selections.iter().find_map(|selection| {
        let Prerequisite::Ready(settings) = &selection.settings else {
            return None;
        };
        ((!selection.selection.test_flow || selection.selection.selects_existing_rules())
            && settings.project.as_deref() == project
            && app.is_none_or(|app| selection.selection.app.as_deref() == Some(app)))
        .then(|| settings.clone())
    })?;
    let mut fact_plan = prepared.fact_plan();
    if scan_html_ids {
        fact_plan.require_html_id_scan(&settings);
    }
    Some((settings, fact_plan))
}
