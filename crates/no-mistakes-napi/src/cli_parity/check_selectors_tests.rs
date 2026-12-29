use super::check_json_impl;
use crate::analyze_project::analyze_project_json_impl;
use serde_json::{json, Value};
use std::path::PathBuf;

fn fixture_root(name: &str) -> String {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-selectors/fixture")
            .join(name),
    )
    .display()
    .to_string()
}

fn check(input: Value) -> Value {
    serde_json::from_str(&check_json_impl(input).unwrap()).expect("valid JSON report")
}

fn analyze(input: Value) -> Value {
    serde_json::from_str(&analyze_project_json_impl(input).unwrap()).expect("valid JSON report")
}

fn check_report(root: &str, report: Value) -> Value {
    analyze(json!({ "root": root, "reports": [report] }))["reports"][0]["result"].take()
}

fn rule_ids(report: &Value) -> Vec<&str> {
    report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect()
}

#[test]
fn check_json_supports_only_skip_and_groups() {
    let mixed = fixture_root("mixed");
    let only_catalog = check(json!({ "root": mixed, "only": ["requires:schemaCatalogPath"] }));
    let ids = rule_ids(&only_catalog);
    assert!(ids.contains(&"postgres-object-naming"), "{only_catalog}");
    assert!(ids.contains(&"postgres-column-naming"), "{only_catalog}");
    assert!(!ids.contains(&"agents-md-max-size"), "{only_catalog}");
    assert_eq!(
        only_catalog["skippedRules"],
        json!([{
            "reason": "excluded-by-only",
            "rule": "agents-md-max-size",
            "selector": "requires:schemaCatalogPath",
        }])
    );

    let skip_wins = check(json!({
        "root": mixed,
        "only": ["requires:schemaCatalogPath"],
        "skip": ["postgres-object-naming"],
    }));
    assert_eq!(rule_ids(&skip_wins), vec!["postgres-column-naming"]);
    assert_eq!(
        skip_wins["skippedRules"],
        json!([
            {
                "reason": "excluded-by-only",
                "rule": "agents-md-max-size",
                "selector": "requires:schemaCatalogPath",
            },
            {
                "reason": "matched-skip",
                "rule": "postgres-object-naming",
                "selector": "postgres-object-naming",
            }
        ])
    );

    let missing = fixture_root("missing-catalog");
    let skipped_missing = check(json!({
        "root": missing,
        "skip": ["requires:schemaCatalogPath"],
    }));
    assert!(
        skipped_missing.get("incomplete").is_none(),
        "{skipped_missing}"
    );
    assert_eq!(
        skipped_missing["skippedRules"],
        json!([{
            "reason": "matched-skip",
            "rule": "postgres-object-naming",
            "selector": "requires:schemaCatalogPath",
        }])
    );

    let skipped_group = check(json!({ "root": mixed, "skip": ["group:postgres"] }));
    assert_eq!(
        skipped_group["skippedRules"],
        json!([
            { "reason": "matched-skip", "rule": "postgres-column-naming", "selector": "group:postgres" },
            { "reason": "matched-skip", "rule": "postgres-object-naming", "selector": "group:postgres" }
        ])
    );
}

#[test]
fn check_json_rejects_unknown_selectors_early() {
    let mixed = fixture_root("mixed");
    for (input, needle_a, needle_b) in [
        (
            json!({ "root": mixed, "only": ["postgres-object-namng"] }),
            "postgres-object-namng",
            "postgres-object-naming",
        ),
        (
            json!({ "root": mixed, "skip": ["requires:database"] }),
            "requires:database",
            "schemaCatalogPath",
        ),
        (
            json!({ "root": mixed, "skip": ["group:unknown-group"] }),
            "group:unknown-group",
            "postgres",
        ),
    ] {
        let err = check_json_impl(input).unwrap_err().to_string();
        assert!(err.contains(needle_a) && err.contains(needle_b), "{err}");
    }
}

#[test]
fn analyze_project_isolates_check_selector_scopes_and_rejects_invalid_inputs() {
    let mixed = fixture_root("mixed");
    let standalone_only = check(json!({ "root": mixed, "only": ["requires:schemaCatalogPath"] }));
    let standalone_skip = check(json!({ "root": mixed, "skip": ["requires:schemaCatalogPath"] }));
    let batched = analyze(json!({
        "root": mixed,
        "reports": [
                { "id": "catalog", "type": "check", "only": ["requires:schemaCatalogPath"] },
                { "id": "static", "type": "check", "skip": ["requires:schemaCatalogPath"] },
                {
                    "id": "none",
                    "type": "check",
                    "skip": ["agents-md-max-size", "requires:schemaCatalogPath"]
                }
            ]
    }));
    let reports = batched["reports"].as_array().unwrap();
    assert_eq!(reports[0]["result"], standalone_only);
    assert_eq!(reports[1]["result"], standalone_skip);
    assert_eq!(reports[2]["result"]["rules"], json!([]));
    assert_eq!(
        reports[2]["result"]["skippedRules"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    for bad_report in [
        json!({ "type": "check", "only": ["requires:database"] }),
        json!({ "type": "check", "only": "requires:schemaCatalogPath" }),
    ] {
        assert!(
            analyze_project_json_impl(json!({ "root": mixed, "reports": [bad_report] })).is_err()
        );
    }
}

#[test]
fn analyze_project_validates_selected_rule_options() {
    let root = fixture_root("../../rules/no-cross-package-relative-imports/fixture");
    let config = "allow-unknown-target.yml";
    let skip = ["no-cross-package-relative-imports"];
    let standalone = check(json!({ "root": root, "config": config, "skip": skip }));
    let batched = analyze(json!({
        "root": root,
        "config": config,
        "reports": [{ "type": "check", "skip": skip }],
    }));
    assert_eq!(batched["reports"][0]["result"], standalone);
    assert_eq!(standalone["skippedRules"][0]["rule"], skip[0]);
}

#[test]
fn standalone_and_batched_checks_select_assert_no_fetch() {
    let root = fixture_root("../../react-traits-config/assert-no-fetch/fixture");
    for (key, selector, expected_findings) in [
        ("only", "assert-no-fetch", 1),
        ("skip", "assert-no-fetch", 0),
        ("skip", "group:react", 0),
    ] {
        let standalone = check(json!({ "root": root, (key): [selector] }));
        assert_eq!(
            standalone["react"].as_array().unwrap().len(),
            expected_findings
        );
        if expected_findings == 0 {
            assert_eq!(standalone["skippedRules"][0]["rule"], "assert-no-fetch");
        }
        let batched = check_report(&root, json!({ "type": "check", (key): [selector] }));
        assert_eq!(batched, standalone);
    }
}

#[test]
fn analyze_project_skips_graph_prerequisites_for_excluded_rules() {
    let root = fixture_root("../../../fixtures/check/graph-root-failure");
    let skip = ["forbidden-dependencies"];
    let standalone = check(json!({ "root": root, "skip": skip }));
    assert!(standalone.get("incomplete").is_none(), "{standalone}");
    assert_eq!(standalone["skippedRules"][0]["rule"], skip[0]);
    let batched = check_report(&root, json!({ "type": "check", "skip": skip }));
    assert_eq!(batched, standalone);
}

#[path = "check_selectors_tests/files.rs"]
mod check_files_tests;
