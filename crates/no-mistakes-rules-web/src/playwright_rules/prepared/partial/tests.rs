use super::{config, PreparationOptions};
use crate::playwright_rules::prepared::{downcast_state, prepare_with_settings};
use no_mistakes_core::codebase::check_outcome::Prerequisite;
use no_mistakes_core::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::collections::BTreeMap;
use std::sync::Arc;

fn settings(project: Option<&str>) -> config::Settings {
    config::Settings {
        frontend_root: "app".to_string(),
        playwright_configs: vec![],
        project: project.map(str::to_string),
        test_include: vec![],
        test_exclude: vec![],
        ignore_routes: vec![],
        rewrites: vec![],
        navigation_helpers: vec![],
        route_coverage_sources: Vec::new(),
        route_coverage_vitest: Default::default(),
        selector_wrappers: vec![],
        selector_attributes: vec![],
        test_id_attribute_override: None,
        component_selector_attributes: BTreeMap::new(),
        html_ids: false,
        selector_roots: vec!["app".to_string()],
        selector_include: vec![],
        selector_exclude: vec![],
    }
}

#[test]
fn wrapped_directory_uncertainty_keeps_frontend_uniqueness_checks() {
    let root = crate::test_support::playwright_fixture_path(&[
        "codebase-analysis",
        "playwright-mixed-projects",
    ]);
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(
        "../../../../../../test-cases/codebase-analysis/playwright-mixed-projects/fixture/unique.yml"
    ))
    .unwrap();
    for file in ["wrapped-dir.config.ts", "wrapped-child-dir.config.ts"] {
        let path = root.join(file);
        let snapshot = Arc::new(VisiblePathSnapshot::from_paths(
            &root,
            &[path.clone(), root.join("app/page.tsx")],
        ));
        let prepared = prepare_with_settings(
            &root,
            &config,
            snapshot,
            Default::default(),
            Default::default(),
            PreparationOptions {
                partial: true,
                ..Default::default()
            },
            &mut |_, _, _| {
                let mut settings = settings(None);
                settings.playwright_configs = vec![path.clone()];
                Ok(settings)
            },
        )
        .unwrap()
        .unwrap();
        assert!(prepared.failures().is_empty(), "{file}");
        assert!(
            matches!(
                downcast_state(&prepared).unwrap().selections[0].settings,
                Prerequisite::Ready(_)
            ),
            "{file}"
        );
    }
}
