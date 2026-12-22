use super::matrix_tests::parse_one;
use crate::codebase::test_discovery::compile_project_filter;
use std::collections::BTreeSet;

#[test]
fn jest_30_5_2_path_spellings_match_exactly() {
    let recorded: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../fixtures/test-plan/jest-spellings.json"
    ))
    .unwrap();
    let files: Vec<_> = recorded["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let cases = recorded["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 24);
    for case in cases {
        let config = serde_json::json!({"testMatch":case["testMatch"]});
        let parsed = parse_one("jest.config.json", &config.to_string(), &files);
        assert!(parsed.matcher_warnings.is_empty(), "{config}");
        let filter = compile_project_filter(&parsed).unwrap();
        let selected: BTreeSet<_> = files
            .iter()
            .copied()
            .filter(|file| filter.is_match(file))
            .collect();
        assert_eq!(
            serde_json::json!(selected),
            case["jest_selected"],
            "{config}"
        );
    }
}

#[test]
fn scoped_extglob_keeps_literal_directory_and_internal_dot_segments() {
    let files = [
        "@scope/lib/app.test.js",
        "@scope/lib/app.spec.js",
        "@other/lib/app.test.js",
        "@scope/lib/helper.js",
    ];
    for pattern in [
        "@scope/**/*.@(spec|test).js",
        "./@scope/./**/./*.@(spec|test).js",
        "<rootDir>/./@scope/**/*.@(spec|test).js",
    ] {
        let config = serde_json::json!({"testMatch":[pattern,"!**/missing.js"]});
        let parsed = parse_one("jest.config.json", &config.to_string(), &files);
        assert!(parsed.matcher_warnings.is_empty());
        let filter = compile_project_filter(&parsed).unwrap();
        assert_eq!(
            files.map(|file| filter.is_match(file)),
            [true, true, false, false],
            "{pattern}"
        );
    }
}

#[test]
fn initial_negated_extglob_cannot_restrict_other_positive_candidates() {
    let parsed = parse_one(
        "jest.config.json",
        r#"{"testMatch":["**/*.test.js","!(skip)/**/*.spec.js"]}"#,
        &["a.test.js", "src/b.spec.js"],
    );
    assert!(!parsed.matcher_warnings.is_empty());
    assert!(compile_project_filter(&parsed)
        .unwrap()
        .is_match("src/b.spec.js"));
}
