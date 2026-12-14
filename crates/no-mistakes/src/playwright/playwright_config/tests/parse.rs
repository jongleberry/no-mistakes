use crate::playwright::playwright_config::parse::{parse, parse_from_path};
use crate::playwright::test_support::fixture_source;
use std::path::Path;

#[test]
fn shadowed_writes_and_reads_preserve_exported_projects() {
    for file in [
        "shadow-parameter.ts",
        "read-import.ts",
        "read-use-timeout.ts",
        "metadata-literal.ts",
        "metadata-nested.ts",
        "read-use-workers.ts",
        "read-use-array.ts",
        "read-namespace.ts",
        "read-reporters.ts",
        "read-array.ts",
        "read-list.ts",
        "read-methods.ts",
        "read-members.ts",
        "shadow-rebound.ts",
        "shadow-block.ts",
        "shadow-catch.ts",
        "shadow-for.ts",
    ] {
        let source = fixture_source(&["ast-snippets", "playwright_config", file]);
        let parsed =
            parse(&source, Path::new("/repo")).unwrap_or_else(|error| panic!("{file}: {error}"));
        assert_eq!(parsed.projects.len(), 1, "{file}");
        assert_eq!(parsed.projects[0].test_dir, "browser", "{file}");
    }
}

#[test]
fn written_export_rejects_the_initial_spread_projects() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "written-root.ts"]);
    let error = parse(&source, Path::new("/repo"))
        .err()
        .expect("written root must be uncertain");
    let unresolved = error
        .downcast_ref::<super::super::UnresolvedProjects>()
        .unwrap();
    assert_eq!(unresolved.1, 2);
}

#[test]
fn parse_returns_default_when_no_default_export() {
    let source = "const x = 1;";
    let parsed = parse(source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].test_dir, ".");
}

#[test]
fn parses_test_dir_and_match() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "test-dir-and-match.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.name, None);
    assert_eq!(parsed.projects[0].test_dir, "./tests/e2e");
    assert_eq!(parsed.projects[0].test_match, vec!["**/*.spec.ts"]);
}

#[test]
fn parse_from_path_handles_valid_config() {
    let source = "export default { testDir: './custom-dir' };";
    let parsed = parse_from_path(
        source,
        Path::new("custom.config.ts"),
        Path::new("/custom/repo"),
    )
    .unwrap();

    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].test_dir, "./custom-dir");
}

#[test]
fn parse_from_path_surfaces_parser_errors() {
    let err = parse_from_path(
        "await page.goto(",
        Path::new("playwright.config.ts"),
        Path::new("/repo"),
    )
    .err()
    .unwrap();

    assert!(format!("{err:#}").contains("playwright.config.ts"));
}

#[test]
fn parser_handles_parenthesized_expressions() {
    let source = "export default ({ testDir: 'parenthesized' });";
    let parsed = parse(source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "parenthesized");
}

#[test]
fn property_key_name_handles_edge_cases() {
    let source = "export default { ['computed']: 'value' };";
    let parsed = parse(source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "."); // default if not found
}

#[test]
fn unsupported_project_lists_never_fall_back_to_the_root() {
    for name in [
        "non-object-project.ts",
        "project-factory.ts",
        "project-getter.ts",
    ] {
        let source = fixture_source(&["ast-snippets", "playwright_config", name]);
        let error = parse(&source, Path::new("/repo")).err().expect(name);
        assert!(
            error.is::<super::super::UnresolvedProjects>(),
            "{name}: {error}"
        );
    }
}

#[test]
fn trailing_computed_key_leaves_playwright_projects_uncertain() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "computed-last.ts"]);
    let error = parse(&source, Path::new("/repo"))
        .err()
        .expect("unresolved project selection");
    assert!(error.is::<super::super::UnresolvedProjects>());
    assert_eq!(error.to_string(), "playwright.config.ts: cannot determine Playwright projects. Use an inline array of project objects.");
}

#[test]
fn parser_handles_advanced_assignment_targets() {
    let source = "export default { use: { baseURL: (x = 'y') } };";
    let parsed = parse(source, Path::new("/repo")).unwrap();
    assert!(!parsed.projects.is_empty());
}

#[test]
fn parses_projects_with_inheritance() {
    let source = fixture_source(&[
        "ast-snippets",
        "playwright_config",
        "projects-with-inheritance.ts",
    ]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects.len(), 2);
    assert_eq!(parsed.projects[0].test_dir, "./tests");
    assert_eq!(parsed.projects[0].test_ignore, vec!["**/skip/**"]);
    assert_eq!(
        parsed.projects[0].base_url.as_deref(),
        Some("http://localhost:3000")
    );
    assert_eq!(
        parsed.projects[0].test_id_attribute.as_deref(),
        Some("data-pw")
    );
    assert_eq!(parsed.projects[1].test_dir, "./e2e");
    assert_eq!(parsed.projects[1].test_match, vec!["**/*.pw.ts"]);
    assert_eq!(
        parsed.projects[1].test_id_attribute.as_deref(),
        Some("data-test")
    );
    assert_eq!(parsed.test_id_attributes(), vec!["data-pw", "data-test"]);
}

#[test]
fn parses_top_level_base_url_and_string_ignore() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "top-level-base-url.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(
        parsed.projects[0].base_url.as_deref(),
        Some("http://localhost:5173")
    );
    assert_eq!(parsed.projects[0].test_ignore, vec!["**/skip/**"]);
    assert_eq!(
        parsed.projects[0].test_id_attribute.as_deref(),
        Some("data-test-id")
    );
}

#[test]
fn parses_default_export_identifier() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "default-identifier.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./identifier-tests");
    assert_eq!(parsed.projects[0].test_match, vec!["**/*.identifier.ts"]);
    assert_eq!(
        parsed.projects[0].base_url.as_deref(),
        Some("http://localhost:4100")
    );
    assert_eq!(
        parsed.projects[0].test_id_attribute.as_deref(),
        Some("data-identifier")
    );
}

#[test]
fn parses_define_config_identifier_argument() {
    let source = fixture_source(&[
        "ast-snippets",
        "playwright_config",
        "define-config-identifier.ts",
    ]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./define-config-tests");
    assert_eq!(parsed.projects[0].test_match, vec!["**/*.define-config.ts"]);
}

#[test]
fn commonjs_final_export_overrides_imported_defaults() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "commonjs-final.cjs"]);
    let config = parse_from_path(
        &source,
        Path::new("playwright.config.cjs"),
        Path::new("/repo"),
    )
    .unwrap();
    assert_eq!(config.projects.len(), 1);
    assert_eq!(config.projects[0].test_dir, "browser");
}

#[test]
fn parses_commonjs_config_exports() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "commonjs-object.cjs"]);
    let parsed = parse_from_path(
        &source,
        Path::new("playwright.config.cjs"),
        Path::new("/repo"),
    )
    .unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./commonjs-object-tests");
    assert_eq!(
        parsed.projects[0].test_match,
        vec!["**/*.commonjs-object.js"]
    );

    // Coverage for assignment_target_path error
    let source = "(1).exports = {}";
    let parsed = parse_from_path(
        source,
        Path::new("playwright.config.cjs"),
        Path::new("/repo"),
    )
    .unwrap();
    assert_eq!(parsed.projects[0].test_dir, ".");
}

#[test]
fn parses_commonjs_define_config_exports() {
    let source = fixture_source(&[
        "ast-snippets",
        "playwright_config",
        "commonjs-define-config.cjs",
    ]);
    let parsed = parse_from_path(
        &source,
        Path::new("playwright.config.cjs"),
        Path::new("/repo"),
    )
    .unwrap();
    assert_eq!(
        parsed.projects[0].test_dir,
        "./commonjs-define-config-tests"
    );
    assert_eq!(
        parsed.projects[0].test_match,
        vec!["**/*.commonjs-define-config.js"]
    );
    assert_eq!(
        parsed.projects[0].base_url.as_deref(),
        Some("http://localhost:5100")
    );
}

#[test]
fn unresolved_projects_do_not_select_the_root_smoke_directory() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/projects");
    let error = super::super::load::load(&dir, Path::new("playwright.config.ts"))
        .err()
        .expect("project list must be resolved");
    assert!(
        error
            .to_string()
            .contains("cannot determine Playwright projects"),
        "{error}"
    );
}

#[test]
fn quoted_selection_keys_preserve_the_test_directory_and_matcher() {
    let source = fixture_source(&["ast-snippets", "playwright_config", "quoted-selection.ts"]);
    let parsed = parse(&source, Path::new("/repo")).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "browser");
    assert_eq!(parsed.projects[0].test_match, ["**/*.pw.ts"]);
}

#[test]
fn metadata_setters_can_change_shared_selector_settings() {
    for file in [
        "metadata-setter.ts",
        "metadata-alias.ts",
        "metadata-dynamic.ts",
    ] {
        let source = fixture_source(&["ast-snippets", "playwright_config", file]);
        let error = parse(&source, Path::new("/repo")).err().expect(file);
        assert!(error.is::<super::super::UnresolvedProjects>(), "{file}");
    }
}
