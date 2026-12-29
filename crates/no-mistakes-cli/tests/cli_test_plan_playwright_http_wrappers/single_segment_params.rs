#[test]
fn single_segment_params_do_not_match_multi_segment_calls_and_native_fetch_is_excluded() {
    let matched_param = report_in(
        "playwright-http-wrappers-boundaries",
        &[
            "tests",
            "plan",
            "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            "backend/user.ts",
        ],
    );
    assert_eq!(
        matched_param["groups"][0]["selected"],
        json!(["e2e/users.spec.ts"])
    );

    let matched_wildcard = report_in(
        "playwright-http-wrappers-boundaries",
        &[
            "tests",
            "plan",
            "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            "backend/files.ts",
        ],
    );
    assert_eq!(
        matched_wildcard["groups"][0]["selected"],
        json!(["e2e/users.spec.ts"])
    );

    let unmatched_extra_segment = report_in(
        "playwright-http-wrappers-boundaries",
        &[
            "tests",
            "plan",
            "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            "backend/item.ts",
        ],
    );
    assert_eq!(unmatched_extra_segment["groups"][0]["selected"], json!([]));
    assert!(unmatched_extra_segment["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(
            |warning| warning["type"] == "playwright-backend-unreachable"
                && warning["file"] == "backend/item.ts"
        ));

    let http_deps = report_in(
        "playwright-http-wrappers-boundaries",
        &[
            "dependencies",
            "--relationship",
            "http",
            "web/http/users.ts",
        ],
    );
    let http_targets: Vec<_> = http_deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap())
        .collect();
    assert_eq!(http_targets, vec!["backend/files.ts", "backend/user.ts"]);
}
