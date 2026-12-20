use super::parse_config_input;
use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::types::{ConfigProject, Framework};
use anyhow::Result;
use std::path::Path;

fn config_project(
    root: &Path,
    raw: &str,
    config_dir: &Path,
    source: &str,
    visible_files: Option<&crate::fx::PathSet>,
) -> Result<ConfigProject> {
    let empty = crate::fx::PathSet::default();
    let visible = visible_files.unwrap_or(&empty);
    let path = root.join(raw);
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    };
    let catalog = TsConfigCatalog::forced(root, tsconfig, None);
    let resolver = ScopedImportResolver::from_visible(&catalog, visible);
    let input = ConfigProjectInput {
        root,
        framework: Framework::Jest,
        raw,
        path: &path,
        source,
        config_dir,
        resolver: &resolver,
    };
    Ok(parse_config_input(&input, visible_files)?.remove(0))
}

fn project(source: &str, visible: &[&str]) -> ConfigProject {
    let root = Path::new("/repo");
    let files = visible
        .iter()
        .map(|rel| root.join(rel))
        .collect::<crate::fx::PathSet>();
    let raw = if source.trim_start().starts_with('{') {
        "jest.config.json"
    } else {
        "jest.config.js"
    };
    config_project(root, raw, root, source, Some(&files)).unwrap()
}

#[test]
fn test_match_literals_become_include_globs() {
    let parsed = project(
        r#"module.exports = { testMatch: ["**/*.test.ts", "<rootDir>/src/**/*.spec.ts"] };"#,
        &["src/value.test.ts"],
    );
    assert_eq!(
        parsed.include,
        vec!["**/*.test.ts".to_string(), "src/**/*.spec.ts".to_string()]
    );
    assert!(parsed.vitest_setup.is_empty());
    assert_eq!(parsed.config.as_deref(), Some("jest.config.js"));
}

#[test]
fn test_regex_matches_visible_files_into_include() {
    let parsed = project(
        r#"module.exports = { testRegex: "value.test.ts$" };"#,
        &["src/value.test.ts", "src/other.ts"],
    );
    assert_eq!(parsed.include, vec!["src/value.test.ts".to_string()]);
}

#[test]
fn empty_matchers_use_shared_vitest_jest_globs() {
    let parsed = project("module.exports = {};", &["src/value.test.ts"]);
    assert!(parsed
        .include
        .iter()
        .any(|pattern| pattern == "**/*.test.ts"));
    assert!(parsed.vitest_setup.is_empty());
}

#[test]
fn test_regex_and_test_match_are_unioned() {
    let parsed = project(
        r#"module.exports = { testMatch: ["**/*.spec.ts"], testRegex: "value.test.ts$" };"#,
        &["src/value.test.ts"],
    );
    assert!(parsed.include.contains(&"**/*.spec.ts".to_string()));
    assert!(parsed.include.contains(&"src/value.test.ts".to_string()));
}

#[test]
fn root_dir_and_relative_test_match_patterns_normalize() {
    let root = Path::new("/repo");
    let files = crate::fx::PathSet::default();
    let parsed = config_project(
        root,
        "jest.config.js",
        root,
        r#"module.exports = { testMatch: ["<rootDir>", "./src/**/*.test.ts"] };"#,
        Some(&files),
    )
    .unwrap();
    assert!(parsed
        .include
        .iter()
        .any(|pattern| pattern == "." || pattern.is_empty() || pattern == "/repo"));
    assert!(parsed
        .include
        .iter()
        .any(|pattern| pattern.ends_with("src/**/*.test.ts")));
}

#[test]
fn nested_config_sets_scope() {
    let root = Path::new("/repo");
    let config_dir = root.join("packages/app");
    let files = crate::fx::PathSet::default();
    let parsed = config_project(
        root,
        "packages/app/jest.config.js",
        &config_dir,
        r#"module.exports = { testMatch: ["**/*.test.ts"] };"#,
        Some(&files),
    )
    .unwrap();
    assert_eq!(parsed.scope.as_deref(), Some("packages/app"));
    assert_eq!(
        parsed.include,
        vec!["packages/app/**/*.test.ts".to_string()]
    );
}

#[test]
fn missing_visible_files_skips_test_regex_matches() {
    let root = Path::new("/repo");
    let parsed = config_project(
        root,
        "jest.config.js",
        root,
        r#"module.exports = { testRegex: "value\\.test\\.ts$" };"#,
        None,
    )
    .unwrap();
    assert!(parsed.include.is_empty());
}

#[test]
fn invalid_test_regex_is_an_error() {
    let root = Path::new("/repo");
    let files = crate::fx::PathSet::default();
    let error = config_project(
        root,
        "jest.config.js",
        root,
        r#"module.exports = { testRegex: "(" };"#,
        Some(&files),
    )
    .unwrap_err();
    assert!(error.to_string().contains("invalid Jest testRegex"));
}

#[test]
fn nested_root_dir_test_match_is_not_double_prefixed() {
    let root = Path::new("/repo");
    let config_dir = root.join("packages/app");
    let files = crate::fx::PathSet::default();
    let parsed = config_project(
        root,
        "packages/app/jest.config.js",
        &config_dir,
        r#"module.exports = { testMatch: ["<rootDir>/src/**/*.test.ts"] };"#,
        Some(&files),
    )
    .unwrap();
    assert_eq!(
        parsed.include,
        vec!["packages/app/src/**/*.test.ts".to_string()]
    );
}

#[test]
fn unmatched_test_regex_does_not_fall_back_to_default_globs() {
    let parsed = project(
        r#"module.exports = { testRegex: "integration/.*" };"#,
        &["src/value.test.ts"],
    );
    assert!(parsed.include.is_empty());
}

#[test]
fn quoted_json_test_match_keys_are_parsed() {
    let parsed = project(
        r#"{ "testMatch": ["integration/**/*.test.js"] }"#,
        &["src/value.test.ts"],
    );
    assert_eq!(parsed.include, vec!["integration/**/*.test.js".to_string()]);
}

#[test]
fn test_path_ignore_patterns_apply_as_full_path_regexes() {
    let parsed = project(
        r#"module.exports = {
            testMatch: ["**/*.test.ts"],
            testPathIgnorePatterns: ["/fixtures/", "<rootDir>/e2e/"]
        };"#,
        &[
            "src/keep.test.ts",
            "src/fixtures/drop.test.ts",
            "e2e/skip.test.ts",
        ],
    );
    assert_eq!(
        parsed.exclude,
        vec![
            "e2e/skip.test.ts".to_string(),
            "src/fixtures/drop.test.ts".to_string()
        ]
    );
}

#[test]
fn invalid_test_path_ignore_pattern_is_an_error() {
    let root = Path::new("/repo");
    let files = crate::fx::PathSet::default();
    let error = config_project(
        root,
        "jest.config.js",
        root,
        r#"module.exports = { testPathIgnorePatterns: ["("] };"#,
        Some(&files),
    )
    .unwrap_err();
    assert!(error
        .to_string()
        .contains("invalid Jest testPathIgnorePatterns"));
}

#[test]
fn roots_and_root_dir_scope_include_and_setup_dependencies() {
    let parsed = project(
        r#"module.exports = {
            rootDir: "packages/app",
            roots: ["<rootDir>/src"],
            testMatch: ["**/*.test.ts"],
            setupFiles: ["<rootDir>/setup/env.ts"],
            setupFilesAfterEnv: ["./setup/after.ts"],
            globalSetup: "<rootDir>/setup/global-up.ts",
            globalTeardown: "<rootDir>/setup/global-down.ts",
            testTimeout: 12000
        };"#,
        &[
            "packages/app/src/a.test.ts",
            "packages/app/setup/env.ts",
            "packages/app/setup/after.ts",
            "packages/app/setup/global-up.ts",
            "packages/app/setup/global-down.ts",
        ],
    );
    assert_eq!(parsed.scope.as_deref(), Some("packages/app/src"));
    assert_eq!(parsed.include, vec!["packages/app/src/**/*.test.ts"]);
    assert_eq!(parsed.vitest_setup.len(), 4);
    assert!(parsed
        .vitest_setup
        .iter()
        .all(|s| s.resolved_path.is_some()));
    assert_eq!(
        parsed.declared_deadlines.case.as_ref().map(|d| &d.value),
        Some(&crate::integration_tests::types::DeadlineValue::Known(
            12000.0
        ))
    );
}

#[test]
fn package_json_jest_field_is_parsed() {
    let root = Path::new("/repo");
    let files = [
        root.join("packages/pkg/tests/a.test.ts"),
        root.join("packages/pkg/tests/skip/b.test.ts"),
        root.join("packages/pkg/setup.ts"),
    ]
    .into_iter()
    .collect::<crate::fx::PathSet>();
    let parsed = config_project(
        root,
        "packages/pkg/package.json",
        &root.join("packages/pkg"),
        r#"{
            "name": "pkg",
            "jest": {
                "displayName": "pkg",
                "roots": ["<rootDir>/tests"],
                "setupFilesAfterEnv": ["<rootDir>/setup.ts"],
                "testPathIgnorePatterns": ["/skip/"],
                "testTimeout": 9000
            }
        }"#,
        Some(&files),
    )
    .unwrap();
    assert_eq!(parsed.runner_project_arg.as_deref(), Some("pkg"));
    assert_eq!(parsed.scope.as_deref(), Some("packages/pkg/tests"));
    assert_eq!(parsed.exclude, vec!["packages/pkg/tests/skip/b.test.ts"]);
    assert_eq!(parsed.vitest_setup.len(), 1);
    assert_eq!(
        parsed.vitest_setup[0].resolved_path.as_deref(),
        Some(root.join("packages/pkg/setup.ts").as_path())
    );
    assert_eq!(
        parsed.declared_deadlines.case.as_ref().map(|d| &d.value),
        Some(&crate::integration_tests::types::DeadlineValue::Known(
            9000.0
        ))
    );
}

#[test]
fn module_name_mapper_resolves_captures_and_rejects_invalid_regex() {
    let parsed = project(
        r#"module.exports = {
            setupFilesAfterEnv: ["@setup/init"],
            moduleNameMapper: {
                "^@setup/(.*)$": "<rootDir>/test-setup/$1.ts"
            }
        };"#,
        &["test-setup/init.ts"],
    );
    assert_eq!(
        parsed.vitest_setup[0].resolved_path.as_deref(),
        Some(Path::new("/repo/test-setup/init.ts"))
    );

    let root = Path::new("/repo");
    let files = crate::fx::PathSet::default();
    let err = config_project(
        root,
        "jest.config.js",
        root,
        r#"module.exports = { moduleNameMapper: { "(": "<rootDir>/x.ts" } };"#,
        Some(&files),
    )
    .unwrap_err();
    assert!(err.to_string().contains("invalid Jest moduleNameMapper"));
}

#[test]
fn json_config_supports_projects_mapper_global_setups_and_display_name_object() {
    let root = Path::new("/repo");
    let files = [
        root.join("shared/global.ts"),
        root.join("pkg/setup.ts"),
        root.join("pkg/src/a.test.ts"),
    ]
    .into_iter()
    .collect::<crate::fx::PathSet>();
    let parsed = parse_projects(
        root,
        "jest.config.json",
        r#"{
            "globalSetup": "<rootDir>/shared/global.ts",
            "testTimeout": 7000,
            "projects": [
                {
                    "displayName": { "name": "json-proj" },
                    "rootDir": "pkg",
                    "testRegex": ["a\\.test\\.ts$"],
                    "setupFilesAfterEnv": ["@s/setup"],
                    "moduleNameMapper": { "^@s/(.*)$": ["<rootDir>/missing/$1", "<rootDir>/$1.ts"] }
                }
            ]
        }"#,
        &files,
    )
    .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].runner_project_arg.as_deref(), Some("json-proj"));
    assert_eq!(parsed[0].vitest_setup.len(), 2);
    assert!(parsed[0]
        .vitest_setup
        .iter()
        .all(|s| s.resolved_path.is_some()));

    let no_jest = config_project(
        root,
        "package.json",
        root,
        r#"{"name":"empty"}"#,
        Some(&files),
    )
    .unwrap();
    assert!(!no_jest.include.is_empty());
    assert!(config_project(
        root,
        "package.json",
        root,
        r#"{"jest":"bad"}"#,
        Some(&files)
    )
    .is_err());
    assert!(config_project(
        root,
        "jest.config.json",
        root,
        r#"{"projects":[123]}"#,
        Some(&files)
    )
    .is_err());
}

#[test]
fn ast_spread_regex_literal_dynamic_setups_and_missing_projects_are_handled() {
    let root = Path::new("/repo");
    let files = [root.join("src/a.test.ts")]
        .into_iter()
        .collect::<crate::fx::PathSet>();
    let parsed = config_project(
        root,
        "jest.config.js",
        root,
        r#"
            const base = { testRegex: [/a\.test\.ts$/], globalSetup: null };
            module.exports = {
                ...base,
                setupFilesAfterEnv: [...getSetups()],
                moduleNameMapper: { "^@x/(.*)$": ["<rootDir>/$$/$1"] }
            };
        "#,
        Some(&files),
    )
    .unwrap();
    assert_eq!(parsed.include, vec!["src/a.test.ts"]);
    assert_eq!(parsed.vitest_setup.len(), 1);
    assert!(parsed.vitest_setup[0].specifier.is_none());

    let missing_err = parse_projects(
        root,
        "jest.config.js",
        r#"module.exports = { projects: ["<rootDir>/does-not-exist/*"] };"#,
        &files,
    )
    .unwrap_err();
    assert!(missing_err.to_string().contains("matched no config file"));
}

#[test]
fn glob_projects_expand_against_saved_fixture_directory() {
    let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-projects-ownership");
    let root = crate::codebase::ts_resolver::normalize_path(&fixture);
    let visible = crate::codebase::ts_source::VisiblePathSnapshot::new(&root)
        .paths_for(&root)
        .iter()
        .cloned()
        .collect::<crate::fx::PathSet>();
    let parsed = parse_projects(
        &root,
        "jest.config.js",
        r#"module.exports = { projects: ["<rootDir>/packages/*"] };"#,
        &visible,
    )
    .unwrap();
    let names: Vec<_> = parsed
        .iter()
        .filter_map(|p| p.runner_project_arg.as_deref())
        .collect();
    assert!(names.contains(&"beta"), "{names:?}");
    assert!(names.contains(&"gamma"), "{names:?}");
}

fn parse_projects(
    root: &Path,
    raw: &str,
    source: &str,
    visible: &crate::fx::PathSet,
) -> Result<Vec<ConfigProject>> {
    let path = root.join(raw);
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    };
    let catalog = TsConfigCatalog::forced(root, tsconfig, None);
    let resolver = ScopedImportResolver::from_visible(&catalog, visible);
    let input = ConfigProjectInput {
        root,
        framework: Framework::Jest,
        raw,
        path: &path,
        source,
        config_dir: root,
        resolver: &resolver,
    };
    parse_config_input(&input, Some(visible))
}
