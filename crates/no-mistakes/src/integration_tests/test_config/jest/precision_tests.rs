use super::parse_config_input;
use crate::codebase::test_discovery::compile_project_filter;
use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::types::{ConfigProject, Framework};
use std::path::Path;

fn parse_one(raw: &str, source: &str, visible: &[&str]) -> ConfigProject {
    let root = Path::new("/repo");
    let files = visible
        .iter()
        .map(|rel| root.join(rel))
        .collect::<crate::fx::PathSet>();
    let path = root.join(raw);
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    };
    let catalog = TsConfigCatalog::forced(root, tsconfig, None);
    let resolver = ScopedImportResolver::from_visible(&catalog, &files);
    let input = ConfigProjectInput {
        root,
        framework: Framework::Jest,
        raw,
        path: &path,
        source,
        config_dir: root,
        resolver: &resolver,
    };
    parse_config_input(&input, Some(&files)).unwrap().remove(0)
}

#[test]
fn ordered_test_match_negation_excludes_and_re_includes_in_order() {
    let parsed = parse_one(
        "jest.config.js",
        r#"module.exports = {
            testMatch: ["**/*.test.js", "!**/fixtures/**", "**/fixtures/keep.test.js"]
        };"#,
        &[
            "src/app.test.js",
            "fixtures/drop.test.js",
            "fixtures/keep.test.js",
            "src/fixtures/nested.test.js",
        ],
    );
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(filter.is_match("src/app.test.js"));
    assert!(filter.is_match("fixtures/keep.test.js"));
    assert!(!filter.is_match("fixtures/drop.test.js"));
    assert!(!filter.is_match("src/fixtures/nested.test.js"));
}

#[test]
fn negation_before_positive_pattern_is_overridden_by_later_positive() {
    let parsed = parse_one(
        "jest.config.js",
        r#"module.exports = {
            testMatch: ["!**/fixtures/**", "**/*.test.js"]
        };"#,
        &["src/app.test.js", "fixtures/example.test.js"],
    );
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(filter.is_match("src/app.test.js"));
    assert!(filter.is_match("fixtures/example.test.js"));
}

#[test]
fn root_dir_anchored_negation_only_excludes_root_fixtures() {
    let parsed = parse_one(
        "jest.config.js",
        r#"module.exports = {
            testMatch: ["**/*.test.js", "!<rootDir>/fixtures/**"]
        };"#,
        &[
            "fixtures/drop.test.js",
            "src/fixtures/keep.test.js",
            "src/app.test.js",
        ],
    );
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(!filter.is_match("fixtures/drop.test.js"));
    assert!(filter.is_match("src/fixtures/keep.test.js"));
    assert!(filter.is_match("src/app.test.js"));
}

#[test]
fn all_negated_test_match_excludes_only_negated_paths() {
    let parsed = parse_one(
        "jest.config.js",
        r#"module.exports = { testMatch: ["!**/fixtures/**"] };"#,
        &["src/app.test.js", "fixtures/drop.test.js"],
    );
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(filter.is_match("src/app.test.js"));
    assert!(!filter.is_match("fixtures/drop.test.js"));
}

#[test]
fn dynamic_test_match_keeps_wider_selection_instead_of_dropping_negated_files() {
    let parsed = parse_one(
        "jest.config.js",
        r#"module.exports = {
            testMatch: ["**/*.test.js", "!**/fixtures/**", process.env.EXTRA]
        };"#,
        &["src/app.test.js", "fixtures/maybe.test.js"],
    );
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(filter.is_match("src/app.test.js"));
    assert!(filter.is_match("fixtures/maybe.test.js"));
}

#[test]
fn invalid_glob_in_negated_test_match_warns_and_keeps_wider_selection() {
    let parsed = parse_one(
        "jest.config.js",
        r#"module.exports = {
            testMatch: ["**/*.test.js", "!**/[invalid"]
        };"#,
        &["src/app.test.js", "fixtures/keep.test.js"],
    );
    assert_eq!(parsed.matcher_warnings.len(), 1);
    assert_eq!(parsed.matcher_warnings[0].property, "testMatch");
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(filter.is_match("src/app.test.js"));
    assert!(filter.is_match("fixtures/keep.test.js"));

    let invalid_positive = parse_one(
        "jest.config.js",
        r#"module.exports = {
            testMatch: ["**/*.test.js", "!**/fixtures/**", "[invalid"]
        };"#,
        &["src/app.test.js", "fixtures/keep.test.js"],
    );
    assert_eq!(invalid_positive.matcher_warnings.len(), 1);
    assert_eq!(invalid_positive.matcher_warnings[0].property, "testMatch");
    assert!(invalid_positive.exclude.is_empty());
}

#[test]
fn explicit_test_match_is_intersected_with_narrower_roots() {
    let parsed = parse_one(
        "jest.config.js",
        r#"module.exports = {
            roots: ["<rootDir>/src/unit"],
            testMatch: ["<rootDir>/src/**/*.test.ts"]
        };"#,
        &["src/unit/keep.test.ts", "src/integration/skip.test.ts"],
    );
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(filter.is_match("src/unit/keep.test.ts"));
    assert!(!filter.is_match("src/integration/skip.test.ts"));
}

#[test]
fn json_duplicate_setup_keys_replace_earlier_values() {
    let parsed = parse_one(
        "jest.config.json",
        r#"{
            "setupFiles": ["<rootDir>/old.js"],
            "setupFiles": ["<rootDir>/new.js"],
            "setupFilesAfterEnv": ["<rootDir>/after.js"],
            "globalSetup": "<rootDir>/old-global.js",
            "globalSetup": null
        }"#,
        &["old.js", "new.js", "after.js", "old-global.js"],
    );
    let resolved: Vec<_> = parsed
        .vitest_setup
        .iter()
        .filter_map(|s| s.resolved_path.as_deref())
        .collect();
    assert_eq!(
        resolved,
        vec![Path::new("/repo/new.js"), Path::new("/repo/after.js")]
    );
}

#[test]
fn repeated_spread_around_negation_expands_both_times_and_cycles_keep_wider_selection() {
    let repeated = parse_one(
        "jest.config.js",
        r#"
            const p = ["**/*.test.js"];
            module.exports = { testMatch: [...p, "!**/fixtures/**", ...p] };
        "#,
        &["src/app.test.js", "fixtures/keep.test.js"],
    );
    let filter = compile_project_filter(&repeated).unwrap();
    assert!(filter.is_match("src/app.test.js"));
    assert!(filter.is_match("fixtures/keep.test.js"));

    let cyclic = parse_one(
        "jest.config.js",
        r#"
            const a = ["**/*.test.js", "!**/fixtures/**", ...b];
            const b = [...a];
            module.exports = { testMatch: a };
        "#,
        &["src/app.test.js", "fixtures/maybe.test.js"],
    );
    let cyclic_filter = compile_project_filter(&cyclic).unwrap();
    assert!(cyclic_filter.is_match("src/app.test.js"));
    assert!(cyclic_filter.is_match("fixtures/maybe.test.js"));
}
