#[test]
fn check_and_playwright_reports_keep_disjoint_same_named_projects() {
    let source = repo_fixture(&[
        "test-cases", "check-runner", "playwright-test-flow", "batch",
    ]);
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let standalone_check = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(json!({ "root": root }))).unwrap(),
    );
    let standalone_playwright = parse_json(
        crate::playwright_check_json_impl(crate::options::test_json_arg(json!({
            "root": root,
            "project": "browser",
            "playwrightConfig": ["alternate.config.ts"],
        }))).unwrap(),
    );
    let check = standalone_check["rules"].as_array().unwrap();
    assert!(!check.is_empty());
    assert!(check.iter().all(|finding| finding["file"] == "e2e/scoped.spec.ts"));
    assert!(standalone_check["incomplete"].is_null(), "{standalone_check}");
    assert!(standalone_playwright.to_string().contains("other/alternate.spec.ts"));

    let output = analyze_project_json_impl(crate::options::test_json_arg(json!({
        "root": root,
        "reports": [
            { "type": "check" },
            {
                "type": "playwrightCheck",
                "project": "browser",
                "playwrightConfig": ["alternate.config.ts"]
            }
        ]
    }))).unwrap();
    assert_eq!(report_results(&output), [standalone_check, standalone_playwright]);
}

#[test]
fn playwright_flow_spec_parse_diagnostic_matches_check_and_analyze_project() {
    let source = repo_fixture(&[
        "test-cases", "check-runner", "playwright-test-flow", "fixture",
    ]);
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let config = ".no-mistakes-parse-error.yml";
    let standalone = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(json!({
            "root": root,
            "config": config,
        })))
        .unwrap(),
    );
    let failure = &standalone["incomplete"][0];
    assert_eq!(failure["consumer"], "playwright-test-flow");
    assert_eq!(failure["file"], "e2e/parse-error.spec.ts");
    let message = failure["message"].as_str().unwrap();
    assert!(message.contains("Expected `}` but found `EOF`"), "{message}");
    assert!(!message.contains("parse-error.spec.ts"), "{message}");

    let batch = analyze_project_json_impl(crate::options::test_json_arg(json!({
        "root": root,
        "config": config,
        "reports": [{ "type": "check" }],
    })))
    .unwrap();
    assert_eq!(report_results(&batch), [standalone]);
}
