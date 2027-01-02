use crate::codebase::check_facts::PlaywrightFactPlan;
use crate::codebase::playwright_hooks::PlaywrightGraphScope;
use crate::codebase::ts_source::VisiblePathSnapshot;
use std::path::Path;

pub(crate) fn fact_plan(
    root: &Path,
    scope: PlaywrightGraphScope<'_>,
    visible_paths: &VisiblePathSnapshot,
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    catalog: Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
) -> anyhow::Result<Option<PlaywrightFactPlan>> {
    let mut merged: Option<PlaywrightFactPlan> = None;
    let mut projects = crate::playwright::playwright_config::GraphProjects::new(
        tsconfig,
        visible_paths.source_store_for(root),
    );
    projects.catalog = catalog;
    projects.unresolved = scope.unresolved;
    for settings in scope.settings {
        let plan = merged.get_or_insert_with(Default::default);
        if scope.integration_routes_only {
            plan.add_integration_route_settings(settings.clone())?;
            continue;
        }
        // Runner discovery may resolve imported project lists beyond the
        // route extractor's static subset. Keep its inventory usable.
        let config = crate::playwright::playwright_config::load_selected(
            root,
            &settings.playwright_configs,
            settings.project.as_deref(),
            Some(&projects.sources),
            Some(&projects),
        )?;
        crate::playwright::analysis::pipeline::extend_fact_plan_with_config(
            plan,
            root,
            settings,
            crate::playwright::analysis::types::UniqueSelectorPolicy::default(),
            visible_paths,
            &config,
            scope.planned_specs,
        )?;
    }
    Ok(merged)
}
