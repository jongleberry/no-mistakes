use super::*;

#[test]
fn analyze_project_validates_selected_rule_options() {
    let root = fixture_root("../../rules/no-cross-package-relative-imports/fixture");
    let config = "allow-unknown-target.yml";
    let skip = ["no-cross-package-relative-imports"];
    let input = json!({ "root": root, "config": config, "skip": skip });
    let standalone = check(input);
    let batched: Value = serde_json::from_str(
        &analyze_project_json_impl(json!({
            "root": root,
            "config": config,
            "reports": [{ "type": "check", "skip": skip }],
        }))
        .unwrap(),
    )
    .unwrap();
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
        let batched: Value = serde_json::from_str(
            &analyze_project_json_impl(json!({
                "root": root,
                "reports": [{ "type": "check", (key): [selector] }],
            }))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(batched["reports"][0]["result"], standalone);
    }
}
