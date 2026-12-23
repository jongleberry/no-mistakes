#[test]
fn prepared_explain_write_rollback_check_matches_standalone() {
    let root = repo_fixture(&[
        "test-cases",
        "rules",
        "postgres-explain-write-rollback",
        "fixture",
        "example",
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
    let findings = standalone["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["rule"], "postgres-explain-write-rollback");
    assert_eq!(findings[0]["file"], "benchmarks/update.sql");
    assert_eq!(findings[0]["line"], 1);
    assert_eq!(findings[0]["target"], "UPDATE");
    assert_eq!(aggregate["reports"][0]["result"], standalone);
}

#[test]
fn prepared_explain_write_rollback_embedded_check_matches_standalone() {
    let root = repo_fixture(&[
        "test-cases",
        "rules",
        "postgres-explain-write-rollback",
        "fixture",
        "embedded",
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
    let findings = standalone["rules"].as_array().unwrap();
    assert!(findings.iter().any(|f| f["file"] == "src/loops.ts"));
    assert!(findings.iter().any(|f| f["file"] == "src/variants.ts"));
    assert!(findings.iter().any(|f| f["file"] == "src/nested/probe.ts"));
    assert!(findings
        .iter()
        .all(|f| f["rule"] == "postgres-explain-write-rollback"));
    let advisories = standalone["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 3);
    assert_eq!(aggregate["reports"][0]["result"], standalone);
}

#[test]
fn prepared_explain_write_rollback_factory_check_matches_standalone() {
    let root = repo_fixture(&[
        "test-cases",
        "rules",
        "postgres-explain-write-rollback",
        "fixture",
        "factory",
    ]);
    let standalone = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(json!({
            "root": root, "config": "query.yml"
        })))
        .unwrap(),
    );
    let aggregate = parse_json(
        analyze_project_json_impl(crate::options::test_json_arg(json!({
            "root": root, "config": "query.yml", "reports": [{ "type": "check" }]
        })))
        .unwrap(),
    );
    let findings = standalone["rules"].as_array().unwrap();
    assert!(!findings.is_empty());
    assert!(findings.iter().all(|f| f["file"].as_str().unwrap().starts_with("src/query/reported")));
    assert_eq!(aggregate["reports"][0]["result"], standalone);
}
