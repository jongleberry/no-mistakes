use super::*;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::schema::{NoMistakesConfig, Project, ProjectType};
use std::collections::BTreeMap;

fn v2_playwright_config() -> NoMistakesConfig {
    let mut config = NoMistakesConfig {
        projects: BTreeMap::from([(
            "web".to_string(),
            Project {
                type_: Some(ProjectType::Nextjs),
                root: Some("apps/web".to_string()),
                ..Project::default()
            },
        )]),
        ..NoMistakesConfig::default()
    };
    config.tests.playwright.test_include = vec!["tests/**/*.spec.ts".to_string()];
    config
}

fn route_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        playwright_routes: true,
        ..GraphBuildPlan::default()
    }
}

#[test]
fn prepare_playwright_settings_with_collects_normalized_roots_on_partial_failure() {
    let root = Path::new("/repo");
    let config = v2_playwright_config();
    let visible = VisiblePathSnapshot::from_paths(root, &[root.join("apps/web/app/page.tsx")]);

    let (settings, failures) =
        prepare_playwright_settings_with(root, route_plan(), &config, &visible, true, |_, _, _| {
            anyhow::bail!("invalid playwright config")
        })
        .expect("partial mode should collect failures");

    assert!(settings.is_empty());
    assert_eq!(failures.len(), 1);
    assert!(failures[0].message.contains("invalid playwright config"));
    assert_eq!(
        failures[0].roots,
        vec![
            normalize_path(&root.join("apps/web/app")),
            normalize_path(&root.join("apps/web")),
        ]
    );
}

#[test]
fn prepare_playwright_settings_with_propagates_error_when_not_partial() {
    let root = Path::new("/repo");
    let config = v2_playwright_config();
    let visible = VisiblePathSnapshot::from_paths(root, &[root.join("apps/web/app/page.tsx")]);

    let error = prepare_playwright_settings_with(
        root,
        route_plan(),
        &config,
        &visible,
        false,
        |_, _, _| anyhow::bail!("invalid playwright config"),
    )
    .err()
    .expect("non-partial mode should fail closed");

    assert!(error.to_string().contains("invalid playwright config"));
}

#[test]
fn prepare_playwright_settings_keeps_nextjs_base_with_multiple_sveltekit_apps() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/playwright/sveltekit-multi-with-next"),
    );
    let config = NoMistakesConfig::default();
    let visible = VisiblePathSnapshot::new(&root);

    let (settings, failures) =
        prepare_playwright_settings(&root, route_plan(), &config, &visible, false)
            .expect("settings should load");

    assert!(failures.is_empty());
    let roots: Vec<_> = settings.iter().map(|s| s.frontend_root.as_str()).collect();
    assert_eq!(
        roots,
        vec!["app", "apps/kit-a/src/routes", "apps/kit-b/src/routes"]
    );
}

#[test]
fn prepare_playwright_settings_drops_dummy_app_when_root_is_sveltekit() {
    let config = NoMistakesConfig::default();
    let fixture = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/playwright/sveltekit-basics"),
    );
    let fixture_visible = VisiblePathSnapshot::from_paths(
        &fixture,
        &[
            fixture.join("package.json"),
            fixture.join("playwright.config.ts"),
            fixture.join("src/routes/weather/+page.svelte"),
        ],
    );
    let base = crate::playwright::config::Settings {
        frontend_root: "app".to_string(),
        playwright_configs: vec![fixture.join("playwright.config.ts")],
        project: None,
        test_include: Vec::new(),
        test_exclude: Vec::new(),
        ignore_routes: Vec::new(),
        rewrites: Vec::new(),
        navigation_helpers: Vec::new(),
        route_coverage_sources: Vec::new(),
        route_coverage_vitest: Default::default(),
        selector_wrappers: Vec::new(),
        selector_attributes: Vec::new(),
        test_id_attribute_override: None,
        component_selector_attributes: Default::default(),
        html_ids: false,
        selector_roots: vec!["app".to_string()],
        selector_include: Vec::new(),
        selector_exclude: Vec::new(),
    };
    let (kit_settings, failures) = prepare_playwright_settings_with(
        &fixture,
        route_plan(),
        &config,
        &fixture_visible,
        false,
        |_, _, _| Ok(base.clone()),
    )
    .expect("settings should load");
    assert!(failures.is_empty());
    let kit_roots: Vec<_> = kit_settings
        .iter()
        .map(|s| s.frontend_root.as_str())
        .collect();
    assert_eq!(kit_roots, vec!["src/routes"]);
}

#[test]
fn settings_from_defaults_keeps_default_app_when_sveltekit_coexists() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/playwright/sveltekit-basics"),
    );
    let visible = VisiblePathSnapshot::from_paths(
        &root,
        &[
            root.join("package.json"),
            root.join("playwright.config.ts"),
            root.join("src/routes/weather/+page.svelte"),
            root.join("web/app/page.tsx"),
        ],
    );
    let settings = crate::playwright::config::settings_from_loaded_v2(
        &root,
        &NoMistakesConfig::default(),
        &[],
        None,
        None,
        &visible,
    )
    .expect("settings should load");
    assert_eq!(settings.frontend_root, "src/routes");

    let next_root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/playwright/sveltekit-multi-with-next"),
    );
    let next_visible = VisiblePathSnapshot::new(&next_root);
    let next_settings = crate::playwright::config::settings_from_loaded_v2(
        &next_root,
        &NoMistakesConfig::default(),
        &[],
        None,
        None,
        &next_visible,
    )
    .expect("settings should load");
    assert_eq!(next_settings.frontend_root, "app");
}
