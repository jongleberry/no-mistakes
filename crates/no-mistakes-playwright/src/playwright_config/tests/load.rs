use crate::playwright_config::load::{load, load_many, select_loaded};
use crate::playwright_config::types::TestProject;
use crate::test_support::fixture_path;
use std::path::{Path, PathBuf};

#[test]
fn load_without_config_uses_default_project() {
    let parsed = load_many(Path::new("/repo"), &[], None).unwrap();
    assert_eq!(parsed.projects[0].test_dir, ".");
    assert!(parsed.projects[0]
        .test_match
        .contains(&"**/*.spec.ts".to_string()));
}

#[test]
fn load_many_without_configs_rejects_project_filter() {
    let err = load_many(Path::new("/repo"), &[], Some("storybook"))
        .err()
        .expect("expected project filter without config to fail");
    assert!(err.to_string().contains("--project requires"));
}

#[test]
fn load_missing_config_errors() {
    let err = load(Path::new("/repo"), Path::new("/repo/missing.ts"))
        .err()
        .expect("expected missing config to fail");
    assert!(err.to_string().contains("does not exist"));
}

#[test]
fn load_many_errors_when_project_filter_matches_no_config() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");
    let err = load_many(&dir, &[config], Some("missing"))
        .err()
        .expect("expected missing config name to fail");
    assert!(err.to_string().contains("no Playwright config found"));
}

#[test]
fn load_many_errors_when_config_is_missing_name_for_filter() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-existing"]);
    let config = dir.join("playwright.config.ts");
    let err = load_many(&dir, &[config], Some("project"))
        .err()
        .expect("expected missing name to fail");
    assert!(err.to_string().contains("must define top-level name"));
}

#[test]
fn validate_config_names_errors_on_duplicate_names() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");
    // Loading the same config twice should error with "duplicated" since both have same name
    let err = load_many(&dir, &[config.clone(), config], None)
        .err()
        .expect("expected duplicate config name to fail");
    assert!(err.to_string().contains("duplicated"));
}

#[test]
fn load_many_without_project_filter_combines_configs() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");
    let storybook = dir.join("playwright.storybook.config.mts");

    // Using `None` as the filter should combine all projects and clear the top-level name
    let result = load_many(&dir, &[config, storybook], None).unwrap();
    assert_eq!(result.name, None);
    assert_eq!(result.projects.len(), 2);
}

#[test]
fn load_many_with_single_config_without_filter_succeeds() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");

    let result = load_many(&dir, &[config], None).unwrap();
    assert_eq!(result.name, None);
    assert_eq!(result.projects.len(), 1);
}

#[test]
fn select_loaded_rejects_an_omitted_relative_config() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-existing"]);
    let relative = PathBuf::from("playwright.config.ts");

    let error = select_loaded(&dir, std::slice::from_ref(&relative), None, &[])
        .err()
        .expect("a requested config must have a corresponding prepared value");

    assert_eq!(
        error.to_string(),
        "Playwright config was not prepared: playwright.config.ts"
    );
}

#[test]
fn load_many_with_matching_project_filter_selects_named_config() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");
    let storybook = dir.join("playwright.storybook.config.mts");
    // config_name_filter=Some("web") exercises the is_some_and closure on line 53
    let result = load_many(&dir, &[config, storybook], Some("web")).unwrap();
    assert_eq!(result.name.as_deref(), Some("web"));
    assert!(!result.projects.is_empty());
}

#[test]
fn load_many_with_single_unnamed_config_selects_inner_project() {
    let dir = fixture_path(&["integration-tests", "basic"]);
    let config = dir.join("playwright.config.ts");

    let result = load_many(&dir, &[config], Some("pw-unit")).unwrap();

    assert_eq!(result.name, None);
    assert_eq!(result.projects.len(), 1);
    assert_eq!(result.projects[0].name.as_deref(), Some("pw-unit"));
}

#[test]
fn load_existing_config_reads_and_parses() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-existing"]);
    let config = dir.join("playwright.config.ts");
    let parsed = load(&dir, &config).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./tests");
}

#[test]
fn load_directory_config_path_returns_read_error() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-existing"]);
    let err = load(&dir, &dir)
        .err()
        .expect("expected directory config path to fail");
    assert!(!err.to_string().is_empty());
}

#[test]
fn load_surfaces_config_parse_errors() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-invalid"]);
    let config = dir.join("playwright.config.ts");

    let err = load(&dir, &config).err().unwrap();

    assert!(format!("{err:#}").contains("playwright.config.ts"));

    let err = load_many(&dir, &[config], None).err().unwrap();
    assert!(format!("{err:#}").contains("playwright.config.ts"));
}

#[test]
fn test_dir_resolves_absolute_relative_and_relative_config_dir() {
    let absolute = TestProject {
        name: None,
        config_dir: PathBuf::from("/repo"),
        test_dir: "/tmp/tests".to_string(),
        test_match: vec![],
        test_ignore: vec![],
        uncertain_config_line: None,
        uncertain_config_name: None,
        pattern_options: Default::default(),
        base_url: None,
        test_id_attribute: Some("data-testid".to_string()),
        unreadable_browser_settings: Vec::new(),
    };
    assert_eq!(
        absolute.test_dir(Path::new("/repo")),
        PathBuf::from("/tmp/tests")
    );

    let absolute_config_relative_test_dir = TestProject {
        name: None,
        config_dir: PathBuf::from("/repo"),
        test_dir: "tests".to_string(),
        test_match: vec![],
        test_ignore: vec![],
        uncertain_config_line: None,
        uncertain_config_name: None,
        pattern_options: Default::default(),
        base_url: None,
        test_id_attribute: Some("data-testid".to_string()),
        unreadable_browser_settings: Vec::new(),
    };
    assert_eq!(
        absolute_config_relative_test_dir.test_dir(Path::new("/repo")),
        PathBuf::from("/repo/tests")
    );

    let relative_config = TestProject {
        name: None,
        config_dir: PathBuf::from("config"),
        test_dir: "tests".to_string(),
        test_match: vec![],
        test_ignore: vec![],
        uncertain_config_line: None,
        uncertain_config_name: None,
        pattern_options: Default::default(),
        base_url: None,
        test_id_attribute: Some("data-testid".to_string()),
        unreadable_browser_settings: Vec::new(),
    };
    assert_eq!(
        relative_config.test_dir(Path::new("/repo")),
        PathBuf::from("/repo/config/tests")
    );
}

#[test]
fn load_bare_config_path_uses_root() {
    // Exercises the bare-path resolution branch in `load` (lines 12-17):
    // passing just a filename (no parent component) should resolve against
    // `root` so the file is found and the parent is set correctly.
    let dir = fixture_path(&["ast-snippets", "playwright_config", "bare-config-path"]);
    let bare = Path::new("playwright.config.ts");
    let parsed = load(&dir, bare).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "tests");
}

#[test]
fn playwright_config_load_source_does_not_read_the_filesystem_directly() {
    let source = include_str!("../load.rs");
    assert!(!source.contains("std::fs::read_to_string"));
    assert!(source.contains("read_prepared_or_open"));
}

#[test]
fn only_selected_configs_require_resolved_projects() {
    let dir = fixture_path(&["ast-snippets", "playwright_config"]);
    let paths = [dir.join("web.ts"), dir.join("mobile.ts")];
    let selected = load_many(&dir, &paths, Some("web")).unwrap();
    assert_eq!(selected.projects[0].test_dir, "./browser");
    let error = load_many(&dir, &paths, Some("mobile")).err().unwrap();
    assert!(error.is::<super::super::UnresolvedProjects>());
}

#[test]
fn project_writes_do_not_block_other_named_configs() {
    let dir = fixture_path(&["ast-snippets", "playwright_config"]);
    let configs = [dir.join("written-root.ts"), dir.join("reporter-push.ts")];
    let parsed = load_many(&dir, &configs, Some("healthy")).unwrap();
    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].test_dir, "browser");
    let error = load_many(&dir, &configs, Some("changed")).err().unwrap();
    assert!(error.is::<super::super::UnresolvedProjects>());
}

#[test]
fn rewritten_name_cannot_be_used_to_skip_a_config() {
    let dir = fixture_path(&["ast-snippets", "playwright_config"]);
    let configs = [dir.join("written-name.ts"), dir.join("reporter-push.ts")];
    let error = load_many(&dir, &configs, Some("healthy")).err().unwrap();
    assert!(error.is::<super::super::UnresolvedProjects>());
}

#[test]
fn generator_arguments_can_escape_through_yield() {
    let dir = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    for file in [
        "generator.ts",
        "expression.ts",
        "nested.ts",
        "replaced.ts",
        "fixture-alias.ts",
    ] {
        let error = load(&dir, &dir.join(file)).err().expect(file);
        assert!(
            error.to_string().contains("A call may mutate"),
            "{file}: {error}"
        );
    }
}

#[test]
fn helper_parameters_do_not_imply_a_config_merge() {
    let dir = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    let error = load(&dir, &dir.join("helper.ts"))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("Keep helper parameters separate"), "{error}");
    assert!(!error.contains("Combine"), "{error}");
}

#[test]
fn generator_calls_preserve_nested_writes_and_callback_checks() {
    let dir = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    for file in ["reporter.ts", "unsafe-callback.ts"] {
        let error = load(&dir, &dir.join(file)).err().expect(file);
        assert!(
            error
                .to_string()
                .contains("cannot determine Playwright projects"),
            "{file}: {error}"
        );
    }
    for file in ["primitive.ts", "callback.ts"] {
        let config = load(&dir, &dir.join(file)).expect(file);
        assert_eq!(config.projects[0].test_dir, "browser", "{file}");
    }
}

#[test]
fn rule_selection_follows_single_wrapped_factory_while_multi_config_keeps_wrapper_uncertainty() {
    let root = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    let sources = crate::test_support::CountingSourceAccess::default();
    let a = root.join("wrapped-named-a.config.mts");
    let b = root.join("wrapped-named-b.config.mts");
    let single = [a.clone()];
    let both = [a, b];
    let loaded =
        crate::playwright_config::load_configs_with_sources(&root, &both, Some(&sources)).unwrap();

    let selected =
        crate::playwright_config::select_loaded_for_rules(&root, &single, Some("web"), &loaded)
            .unwrap();
    assert_eq!(selected.name.as_deref(), Some("web"));
    assert_eq!(selected.projects.len(), 1);
    assert_eq!(selected.projects[0].test_dir, "./tests");

    let child = crate::playwright_config::select_loaded_for_rules(
        &root,
        &single,
        Some("chromium"),
        &loaded,
    )
    .unwrap();
    assert_eq!(child.projects.len(), 1);
    assert_eq!(child.projects[0].name.as_deref(), Some("chromium"));

    let unfiltered =
        crate::playwright_config::select_loaded_for_rules(&root, &both, None, &loaded).unwrap();
    assert_eq!(unfiltered.projects.len(), 2);

    let multi_err =
        crate::playwright_config::select_loaded_for_rules(&root, &both, Some("web"), &loaded)
            .err()
            .expect("multi-config named selection must keep wrapper uncertainty");
    assert!(multi_err.is::<crate::playwright_config::UnresolvedProjects>());

    let cli_err = select_loaded(&root, &single, Some("web"), &loaded)
        .err()
        .expect("named CLI selection must keep wrapper uncertainty");
    assert!(cli_err.is::<crate::playwright_config::UnresolvedProjects>());
}
