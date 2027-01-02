use super::*;

fn scoped_project(config: &str, scope: Option<&str>) -> ConfigProject {
    ConfigProject {
        config: Some(config.to_string()),
        run_config: None,
        workspace: false,
        policy_name: None,
        runner_project_arg: Some("chromium".to_string()),
        scope: scope.map(str::to_string),
        include: Vec::new(),
        exclude: Vec::new(),
        jest: None,
        directory_fallback: None,
        declared_deadlines: Default::default(),
        unproven_include: Vec::new(),
        any_folder: Default::default(),
        matcher_warnings: Vec::new(),
        vitest_conditions: Default::default(),
        jest_environment: Default::default(),
        runtime_aliases: Default::default(),
        unread_vitest_aliases: Vec::new(),
        additional_suites: Vec::new(),
        vitest_concurrent: false,
        playwright_storage_state: None,
        playwright_patterns: None,
        playwright_dependencies: Vec::new(),
        playwright_name_unresolved: false,
        vitest_setup: Vec::new(),
        module_name_mapper: Vec::new(),
    }
}

#[test]
fn strict_descendant_detects_nested_directories() {
    assert!(is_strict_descendant(
        "playwright",
        "playwright/credentialed"
    ));
    assert!(is_strict_descendant("", "playwright"));
    assert!(is_strict_descendant(".", "playwright"));
    assert!(!is_strict_descendant("playwright", "playwright"));
    assert!(!is_strict_descendant("playwright", "playwright-extra/foo"));
    assert!(!is_strict_descendant(
        "playwright/credentialed",
        "playwright"
    ));
    assert!(!is_strict_descendant("", ""));
}

#[test]
fn owning_projects_drops_ancestor_config_for_nested_spec() {
    let broad = scoped_project("playwright.config.mts", Some("playwright"));
    let nested = scoped_project(
        "playwright.credentialed.config.mts",
        Some("playwright/credentialed"),
    );
    let matched = [(0, &broad, true), (1, &nested, true)];
    let configs: Vec<_> = owning_projects(&matched)
        .map(|(index, project, _)| (index, project.config.as_deref().unwrap()))
        .collect();
    assert_eq!(configs, vec![(1, "playwright.credentialed.config.mts")]);
}

#[test]
fn owning_projects_keeps_sibling_and_equal_scopes() {
    let web = scoped_project("playwright.config.mts", Some("playwright/web"));
    let storybook = scoped_project("playwright.storybook.mts", Some("playwright/storybook"));
    let equal_a = scoped_project("vitest.node.mts", Some("src"));
    let equal_b = scoped_project("vitest.browser.mts", Some("src"));
    let matched = [
        (0, &web, true),
        (1, &storybook, true),
        (2, &equal_a, true),
        (3, &equal_b, true),
    ];
    assert_eq!(owning_projects(&matched).count(), 4);
}

#[test]
fn owning_projects_never_drops_policy_projects() {
    let broad = scoped_project("playwright.config.mts", Some("playwright"));
    let mut policy = scoped_project("playwright.credentialed.config.mts", None);
    policy.policy_name = Some("shared".to_string());
    let matched = [(0, &broad, true), (1, &policy, true)];
    // The policy project (scope == None) survives and does not dominate the
    // broad config, so both targets remain.
    assert_eq!(owning_projects(&matched).count(), 2);
}
