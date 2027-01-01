use super::tests::vitest_setup_args;
use no_mistakes_core::tests::TestFramework;
use std::path::PathBuf;

fn run_fixture_plan(fixture: &str, changed: &str) -> no_mistakes_core::tests::TestPlan {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture)
        .canonicalize()
        .unwrap();
    let mut args = vitest_setup_args(root, vec![changed.into()]);
    args.framework = Some(TestFramework::Playwright);
    no_mistakes_test_plan::plan::detailed_plan(&args).unwrap()
}

fn selected_files(plan: &no_mistakes_core::tests::TestPlan) -> Vec<&str> {
    plan.selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect()
}

#[test]
fn generated_robots_route_change_selects_the_direct_request_spec() {
    let plan = run_fixture_plan("next-metadata-routes", "app/robots.ts");

    assert!(!plan.fallback_triggered, "{plan:?}");
    assert_eq!(selected_files(&plan), vec!["e2e/bot.spec.ts"], "{plan:?}");
    assert_eq!(
        plan.groups
            .iter()
            .find(|group| group.r#type == "coverage")
            .map(|group| group.selected.as_slice()),
        Some(&[][..]),
        "{plan:?}"
    );
    assert!(plan.unaccounted_changed_files.is_empty(), "{plan:?}");
}

#[test]
fn generated_metadata_routes_use_the_next_base_path() {
    let plan = run_fixture_plan("next-metadata-basepath", "web/src/app/robots.ts");

    assert!(!plan.fallback_triggered, "{plan:?}");
    assert_eq!(selected_files(&plan), vec!["e2e/bot.spec.ts"], "{plan:?}");
    assert!(plan.unaccounted_changed_files.is_empty(), "{plan:?}");
}

#[test]
fn head_client_change_selects_the_metadata_spec() {
    let robots = run_fixture_plan("next-metadata-head", "app/robots.ts");
    assert!(!robots.fallback_triggered, "{robots:?}");
    assert_eq!(
        selected_files(&robots),
        vec!["e2e/head.spec.ts"],
        "{robots:?}"
    );
    assert!(robots.unaccounted_changed_files.is_empty(), "{robots:?}");

    let health_head = run_fixture_plan("next-metadata-head", "server/health-head.ts");
    assert_eq!(
        selected_files(&health_head),
        vec!["e2e/health-head.spec.ts"],
        "{health_head:?}"
    );

    let health_get = run_fixture_plan("next-metadata-head", "server/health-get.ts");
    assert!(
        !selected_files(&health_get).contains(&"e2e/health-head.spec.ts"),
        "{health_get:?}"
    );
}
