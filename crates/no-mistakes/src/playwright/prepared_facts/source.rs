use crate::codebase::check_facts::PlaywrightFactPlan;
use crate::codebase::playwright_hooks::{SourceFacts, SourceRequest};
use std::collections::HashMap;
use std::path::Path;

pub(super) fn collect(
    root: &Path,
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    plan: &PlaywrightFactPlan,
    imports: &[crate::codebase::dependencies::extract::ImportedBinding],
    request: SourceRequest<'_, '_>,
) -> SourceFacts {
    let values =
        crate::playwright::selectors::FileValues::with_prepared(path, program, request.semantic);
    let mut selectors = HashMap::new();
    let mut text_targets = HashMap::new();
    let mut integration_routes = Vec::new();
    if let Some(resolution) = plan.module_resolution() {
        for config in plan.integration_route_sources(root, path) {
            integration_routes.extend(crate::playwright::integration_routes::collect(
                root, path, program, source, imports, config, resolution,
            ));
        }
    }
    for source_plan in plan.source_plans_for(path) {
        selectors
            .entry((source_plan.settings_key.clone(), source_plan.scan_html_ids))
            .or_insert_with(Vec::new)
            .extend(crate::playwright::selectors::extract_app_selectors_from_program_from_visible_deferred(
                path,
                source,
                &values,
                &source_plan.selector_regexes,
                &source_plan.visible_files,
                !plan.skip_dynamic_recovery,
            ));
        text_targets
            .entry(source_plan.settings_key.clone())
            .or_insert_with(Vec::new)
            .extend(
                crate::playwright::analysis::app_text::extract_app_text_targets_from_values(
                    root,
                    path,
                    source,
                    &crate::playwright::analysis::app_text::AppTextOptions {
                        selector_attributes: &source_plan.settings.selector_attributes,
                        component_selector_attributes: &source_plan
                            .settings
                            .component_selector_attributes,
                        html_ids: source_plan.settings.html_ids,
                    },
                    &values,
                ),
            );
    }
    for selectors in selectors.values_mut() {
        selectors.sort();
    }
    for targets in text_targets.values_mut() {
        targets.sort();
        targets.dedup();
    }
    SourceFacts {
        next_mappings: path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| crate::codebase::config::NEXT_CONFIG_NAMES.contains(name))
            .map(|_| {
                Box::new(
                    no_mistakes_playwright::nextjs_redirect_destinations::mappings::collect(
                        program,
                    ),
                )
            }),
        selectors,
        text_targets,
        integration_routes,
        static_exports: request
            .collect_exports
            .then(|| crate::playwright::selectors::collect_static_export_values(&values)),
    }
}
