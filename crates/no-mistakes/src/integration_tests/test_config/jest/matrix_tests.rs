use super::parse_config_input;
use crate::codebase::test_discovery::compile_project_filter;
use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::types::{ConfigProject, Framework};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MATRIX_FILES: &[&str] = &[
    ".hidden/secret.test.js",
    "e2e/nested/deep.test.js",
    "e2e/top.test.js",
    "root.test.js",
    "src/.dot.test.js",
    "src/Case.Test.js",
    "src/app.test.js",
    "src/shared.js",
    "src/sub/drop.test.js",
    "src/sub/keep.test.js",
    "src/t1.test.js",
    "src/t2.test.js",
    "src/t3.test.js",
    "test-fixtures/drop.test.js",
    "test-fixtures/keep.test.js",
    "test-fixtures/spec.spec.js",
];

pub(super) fn parse_one(raw: &str, source: &str, visible: &[&str]) -> ConfigProject {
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

fn eval_recorded_case(
    case: &serde_json::Value,
) -> (BTreeSet<&'static str>, BTreeSet<String>, usize) {
    let mut obj = serde_json::Map::new();
    if let Some(root_dir) = case.get("rootDir") {
        obj.insert("rootDir".into(), root_dir.clone());
    }
    if let Some(roots) = case.get("roots") {
        obj.insert("roots".into(), roots.clone());
    }
    obj.insert("testMatch".into(), case["testMatch"].clone());
    let config = serde_json::Value::Object(obj).to_string();
    let parsed = parse_one("jest.config.json", &config, MATRIX_FILES);
    let filter = compile_project_filter(&parsed).unwrap();
    let our_selected: BTreeSet<&'static str> = MATRIX_FILES
        .iter()
        .copied()
        .filter(|rel| filter.is_match(rel))
        .collect();
    let jest_selected: BTreeSet<String> = case["jest_selected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    (our_selected, jest_selected, parsed.matcher_warnings.len())
}

#[test]
fn jest_30_5_2_recorded_test_match_matrix_never_drops_a_test() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-test-match-matrix");
    let raw = std::fs::read_to_string(fixture.join("jest-30.5.2-expected.json")).unwrap();
    let expected: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let wider_with_warning: BTreeSet<&str> = [
        "dollar_char_in_pattern",
        "caret_char_in_pattern",
        "quote_char_in_pattern",
        "hash_comment_leading_pattern",
        "brace_range_positive_reinclude",
        "brace_nested_positive_reinclude",
        "char_class_negated_bang_and_caret",
        "char_class_posix_reinclude",
        "escape_backslash_in_pattern",
        "windows_separator_in_negation",
        "doubled_bang_negation",
        "extglob_negated_bang_alone",
        "extglob_negated_bang_with_roots",
        "extglob_nested_positive",
    ]
    .into_iter()
    .collect();

    let cases = expected["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 49);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let (our_selected, jest_selected, warnings) = eval_recorded_case(case);
        let our_owned: BTreeSet<String> = our_selected.iter().map(|s| (*s).to_string()).collect();
        let missing: Vec<_> = jest_selected.difference(&our_owned).cloned().collect();
        assert!(
            missing.is_empty(),
            "case `{name}` dropped tests Jest 30.5.2 runs: {missing:?}"
        );
        if wider_with_warning.contains(name) {
            assert!(warnings > 0, "case `{name}` widened without warning");
            assert!(
                our_owned.len() > jest_selected.len(),
                "case `{name}` expected wider"
            );
        } else {
            assert_eq!(
                our_owned, jest_selected,
                "case `{name}` should match Jest 30.5.2"
            );
        }
    }
}

#[test]
fn jest_30_5_2_generated_allowed_syntax_combinations_match_without_drops() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-test-match-matrix");
    let raw = std::fs::read_to_string(fixture.join("jest-30.5.2-combos.json")).unwrap();
    let expected: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let cases = expected["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 84);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let (our_selected, jest_selected, warnings) = eval_recorded_case(case);
        let our_owned: BTreeSet<String> = our_selected.iter().map(|s| (*s).to_string()).collect();
        assert_eq!(warnings, 0, "allowed combo `{name}` should not warn");
        assert_eq!(
            our_owned, jest_selected,
            "combo `{name}` diverged from Jest 30.5.2"
        );
    }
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
