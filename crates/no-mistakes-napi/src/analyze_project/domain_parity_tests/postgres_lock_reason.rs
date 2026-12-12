#[test]
fn prepared_lock_reason_check_matches_standalone() {
    let (standalone, aggregate) = lock_reason_reports("advisory");
    assert!(standalone["rules"].as_array().unwrap().is_empty());
    let advisories = standalone["advisories"].as_array().unwrap();
    assert!(!advisories.is_empty());
    assert!(advisories
        .iter()
        .all(|item| item["rule"] == "postgres-lock-reason"));
    assert_eq!(aggregate, standalone);
}

#[test]
fn lock_reason_check_handles_callback_semicolons() {
    let (standalone, aggregate) = lock_reason_reports("callback-semicolons");
    let findings = standalone["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["rule"], "postgres-lock-reason");
    assert_eq!(findings[0]["line"], 14);
    assert_eq!(aggregate, standalone);
}

fn lock_reason_reports(fixture: &str) -> (serde_json::Value, serde_json::Value) {
    let root = repo_fixture(&[
        "test-cases",
        "rules",
        "postgres-lock-reason",
        "fixture",
        fixture,
    ]);
    let standalone = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(json!({
            "root": root, "config": ".no-mistakes.yml"
        })))
        .unwrap(),
    );
    let aggregate = parse_json(
        analyze_project_json_impl(crate::options::test_json_arg(json!({
            "root": root, "config": ".no-mistakes.yml", "reports": [{ "type": "check" }]
        })))
        .unwrap(),
    );
    (standalone, aggregate["reports"][0]["result"].clone())
}
