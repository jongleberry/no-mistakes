use super::fact_plan_partial;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::playwright::config::load_settings_from_visible;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/playwright/partial-wrapped-recovery"),
    )
}

#[test]
fn partial_recovery_resolves_single_remaining_wrapped_config_with_project_filter() {
    let root = fixture_root();
    let visible = VisiblePathSnapshot::new(&root);
    let broken = root.join("playwright.broken.config.mts");
    let wrapped = root.join("playwright.wrapped.config.mts");

    for project in ["chromium", "web"] {
        let mut settings = vec![load_settings_from_visible(
            &root,
            None,
            &[broken.clone(), wrapped.clone()],
            Some(project.to_string()),
            None,
            &visible,
        )
        .expect("settings should load for saved fixture")];

        let (plan, failures) = fact_plan_partial(&root, &mut settings, &visible, Vec::new());

        assert_eq!(
            failures.len(),
            1,
            "project={project}: only the broken config should fail, got {} failures: {:?}",
            failures.len(),
            failures
                .iter()
                .map(|f| (&f.file, &f.message))
                .collect::<Vec<_>>()
        );
        assert_eq!(failures[0].file.as_deref(), Some(broken.as_path()));
        assert_eq!(
            settings.len(),
            1,
            "project={project}: settings should remain after dropping broken config"
        );
        assert_eq!(settings[0].playwright_configs, vec![wrapped.clone()]);
        let plan = plan.expect("partial recovery must build a fact plan for the wrapped config");
        assert!(
            plan.file(&root.join("tests/home.spec.ts")).is_some(),
            "project={project}: expected tests/home.spec.ts in {:?}",
            plan.paths().collect::<Vec<_>>()
        );
    }
}
