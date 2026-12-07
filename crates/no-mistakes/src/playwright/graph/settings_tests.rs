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
